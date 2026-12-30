---
title: Vox Axis UI overhaul — harsh baseline and per-screen plan (38 surfaces)
description: Ground-truth audit of every Vox Axis GUI surface with tier, cluster, copy and 4-state plan, plus the merged multi-repo CV flywheel that proves before/after.
category: plan
topic: gui
domain: vox-axis
authorship: llm
authorship_model: claude-opus-5-5
---

# Vox Axis UI overhaul — baseline and per-screen plan

<!-- kb:summary -->
This plan covers all 33 registered Vox Axis surfaces plus 5 unregistered ones. It is grounded in a 2026-12-18
read-only audit of `crates/vox-gui/ui`. It merges the best visual-review loop from five repos (vox, vox.education,
external-narrative-app, external-spatial-app, external-booking-app) into one before/after gate. Each screen gets a Roman density tier (A/B/C), the
plain-English rename for its jargon, a plan to collapse its button cloud, and a checklist for its four states.
The baseline numbers are measured from code. The visual verdicts are pending the Wave −1 capture, which is
described below. Antigravity `neon` executes the plan through the DAG in `03-antigravity-neon-parallel-dag.md`.
<!-- /kb:summary -->

## 0. Ground truth (audit 2026-12-18)

| Fact | Value | Source |
|---|---|---|
| Nav registry (generated) | `src/generated/surfaceRegistry.generated.ts` (`vox ci gui-surface-registry --write`) | never hand-edit |
| Router | `src/components/layout/surfaceComponents.tsx` switch + `surfaces/decoratorRegistry.ts` | |
| Registered surfaces | 33 (+ Loquela, OnboardingWizard, LudusSandbox, ImperiumInspector, SpeculumLoupePopover unregistered) | |
| Tokens | style-dictionary `tokens/*.json` → `src/styles/tokens.*.generated.css`; themes basalt/travertine/slate/contrast | `pnpm tokens:build` |
| Roman primitives already present | `ui/RomanSurfaceHeader`, `RomanCrestPlate`, `RomanTooltip`, `RomanIcons`, `RomanRotaryKnob`, `EmptyState`, `Backdrop`, `Glass` | **reuse, do not re-create** |
| Shared table | `src/components/ui/DataTable.tsx` — one restyle reaches ~12 table-heavy screens | |
| Art library | `public/assets/romanesque/` (79 files, carrara/slate pairs, v74–v104 concepts, friezes, monuments) | no generator script exists |
| Unicode emoji (ts/tsx) | 11 total, 4 in test fixtures; prod: `gamify/urbs/hydraulicNetwork.ts` (2), `worldRenderer.ts` (1) | `rg` command in 02 §5 |
| Jargon in .tsx (all occurrences) | MENS 72, Scientia 41, Populi 34, Loquela 27, Mercatus 24, Oratio 16, Concilium 12, Ludus 10, Socrates 9 … | |
| Dead/fallback handlers that matter | `layout/Sidebar.tsx:675-680` six `?? (() => {})` session handlers; `Chat/ChatSurface.tsx:778`; `hooks/useBackendStatus.tsx:43` live `refresh: async () => {}` | |
| `<div onClick>` without role/keyboard | `Dashboard/Dashboard.tsx:588,600,612,624` (nav cards — worst), `Catalog/CommandCatalogForm.tsx:359`, `VoxGraph/VoxGraphStatusPanel.tsx:46`, `Gsd/GsdStudioView.tsx:238` | |
| Token debt | `src/styles/tokens.ts` raw zinc/sky-400/violet-400 Tailwind; `--font-mono` resolves to a serif stack | |
| Existing captures | `docs/src/assets/axis/hd` 72 (`<id>-<light|dark>-<1280|2560>.webp`), `ui/e2e/screens` 39, `ui/artifacts/cv-flywheel` 22, voxlang.org `public/assets/axis` 12 | |

## 0.1 Stored-capture critique (2026-12-18, `docs/src/assets/axis/hd/*-1280.webp`, 18 screens)

These verdicts come from the existing HD tour captures. The vision-critic lens that raised each one is in brackets.
They replace "pending Wave −1" for the 18 captured screens. The other 20 still need a capture.

| Finding (lens) | Evidence | Root cause | Fix |
|---|---|---|---|
| Every action is a gold gradient pill in Cinzel caps; Run, Judge, Promote and Close carry equal weight (hierarchy `competing-primary`, ai-look `pill-soup`) | research, memory, mens | `index.css` `.vox-brass-plaque-btn` (68 uses in 15 files) and the global raw-`<button>` rule | **Landed:** plaques are quiet by default, sentence case and body font; only `data-action="primary"` is cast brass; hover glow and lift removed |
| Top bars stack 4–6 status chips (`SESSIONS 4`, `PROVIDERS 5/5`, `CONFIDENCE 98%`, `SHARDS`, `ENTRIES`…) beside nav pills (grouping `too-many-at-rest`) | research, memory | per-surface headers | Wave 1: one `StatusSummary` popover per header |
| Archetype weights shown as 4 gold pills with percentages (copy `jargon`, grouping `should-be-one-menu-deep`) | research | ResearchView | collapse into one "Research style" select |
| Inner jargon in headings: "SCIENTIA · SOURCE SYNTHESIS", "MENS STUDIO", "CURSUS HONORUM · AUTO-MATERIALIZER", "Codex Canon", "Spoke × Size Scorecard" (copy `jargon`) | research, mens, memory | strings | per-row renames in §3 |
| Card-in-card-in-card on Training and Chat's execution rail (ai-look `card-in-card`) | mens, chat-multidock | nested `.rounded-xl` with the global cornice shadow (`index.css` ~444) | Wave 0: only top-level cards get the cornice shadow |
| Caps Cinzel on nav, chips, buttons, headers alike, so nothing stands out (hierarchy `flat-type`) | all | `--font-display` used everywhere | Cinzel reserved for h1/h2 and crest |
| Unbacked metrics in fixtures ("+18.4% MRR@10", "Thrift −85.4%") (copy `wrong-fact` risk) | research, chat | tour fixtures | label fixture values as examples, or source them |
| Main content below the fold at 1280×800: the findings body starts at y≈540 (space `main-below-fold`) | research | 3 stacked control rows | merge controls into one row plus a drawer |

## 1. Merged CV flywheel — "best of all worlds"

The new loop does not replace any of the five. It chains the strongest idea from each:

| Stage | Borrowed from | Mechanism | Pass rule |
|---|---|---|---|
| Baseline safety | **external-spatial-app** `tools/cv-flywheel.ts` | `--mode before` writes `artifacts/axis-overhaul/before-<date>/`; `after` refuses without baseline; no overwrite without `--force`; one shared Chromium | refusal = exit 2 |
| Data safety | **external-booking-app** `realDataFingerprint.ts` | sha256 of seeded fixtures before/after run; screens must render from fixtures, never live userdata | hash unchanged |
| Deterministic DOM audit | **vox** `e2e/review/cv-flywheel.spec.ts` + **vox.education** `@devkit/visual-flywheel` `auditDomSnapshot` + **external-booking-app** hard asserts | overflow, clipped controls, overlap pairs, controls < 44px, theme leaks, one `h1`, Sobel/contrast metrics | zero defects (external-booking-app strictness) |
| Vision critics (7 lenses) | **vox.education** `.claude/agents/gui-critic-*.md` | layout, hierarchy, grouping, copy, a11y, ai-look, space; tiles + visible text; blinded before/after dirs | no open `major` |
| Concept-art fidelity | **vox** `vlmVisionFlywheel.ts` q1–q5 + histogram vs `public/assets/romanesque/*.webp` | tier-appropriate plate per screen (see §3) | ≥ baseline, no regression |
| Score gate | **external-narrative-app** glass critic | weighted composite ≥ 85 **and** no critical defect (fail-closed) | both |
| Critic calibration | **vox.education** `critic-score.ts` + planted defects | rebuild ~40 planted-defect pages from Axis surfaces; recall pinned to prompt/model/set hashes | 2 runs ≥ 90% recall before the gate is trusted |
| Cost control | **vox** `gui-visual-review` `visus_review` cache | VLM calls keyed on screenshot sha256; unchanged screens are free | — |
| Evidence | **vox.education** `critic-sheet.ts` | before/after contact sheets per screen at 390/1440, light+dark | sheet exists per screen |

Capture matrix per screen: widths {390, 1440} (+768 for Tier A), themes {travertine, basalt},
states {empty, active, loading, error/role-locked} = up to 24 frames. Fixtures drive the states. The tour hook
is `VOX_TOUR_DSF=2` when HD frames are needed for docs.

### Before/after proof (the user's ask)
1. **Wave −1 (now, before any code changes):** run the merged capture with `--mode before` on `main`-equivalent
   HEAD. Commit only the JSON report (`artifacts/axis-overhaul/before-*/report.json`). Do not commit the PNGs
   (see `contracts/ci/evidence-asset-allowlist.v1.yaml`).
2. Every wave ends with `--mode after --baseline before-<date>` on its screens. A screen merges only when
   its composite rises, it has no open majors, and the DOM audit shows zero defects.
3. The final wave regenerates `docs/src/assets/axis/hd` and voxlang.org `public/assets/axis`. It also publishes
   one before/after contact sheet per screen and a summary table: composite before → after, majors before → after,
   buttons-at-rest before → after, and jargon hits before → after.

## 2. Capability domains and tiers

| Domain | Screens | Tier |
|---|---|---|
| D1 Portal & Conversation | Dashboard, Chat, Loquela, Onboarding, Gamify, LudusSandbox, ImperiumInspector | A |
| D2 Agent Operations | Flow, Tasks, Mesh, Sub-Agents, GSD, Runs, Needs You, Approvals, Policies | B |
| D3 Knowledge & Publishing | Research, Findings (Scientia), Publications, Discovery, Memory, Search Index, CodeRabbit | B |
| D4 Models & Compute | Models, Training (MENS), Nodes (Populi), Voice (Oratio), Market (Mercatus) | B |
| D5 Precision & Tooling | Console, Browser, Repository, Catalog, Skills, Harness Health, Explorer, SpeculumLoupe | C |
| D6 Shell & Settings | Sidebar, BreadcrumbBar, BottomStatusBar, Omnibar, Settings, all modals/drawers | B (chrome) / C (Settings body) |

## 3. Per-screen plan

**Column key.**
- **Btn:** the whole-file button count from the audit. It is an upper bound.
- **Clusters:** the target capability clusters, at most one primary CTA.
- **Art:** the plate or asset from `public/assets/romanesque/` to use.
- **Copy:** jargon → plain label.

Every screen inherits the 4-state checklist in §4.

### D1 Portal & Conversation (Tier A)
| Screen (file) | Btn | Harsh baseline (code-evident) | Clusters → primary CTA | Art | Copy fixes |
|---|---|---|---|---|---|
| Dashboard `surfaces/Dashboard/Dashboard.tsx` | 14 | 4 nav cards are `<div onClick>` with no role/keys; likely equal-card bento (ai-look `card-grid-cliche`) | Start · Inspect · Needs attention → **"Start a task"** | `v101-backdrop-atrium`, column frame, `v83-frieze-entablature` header | — |
| Chat `surfaces/Chat/ChatSurface.tsx` (+ChatExecutionRail 20) | 21 | best-themed surface; rail is a 20-button cloud; jargon in mode picker | Compose · Context · Route · Review → **Send** | `v103-concept-chat-sanctuary` (reference plate) | "Auto (Socrates)" → "Auto — picks a model"; MENS Routing → "Local model routing"; Urbs/Imperium → "City view" |
| Loquela `surfaces/Loquela/Loquela.tsx` | 23 | unregistered; toast leaks "→ Loquela" | Write · Attach · Cite → **Send** | inherits Chat frame | Loquela → "Composer" |
| Onboarding `surfaces/Onboarding/OnboardingWizard.tsx` | — | thinly themed; must become the teaching flagship | Stepper only → **Next** | `v74-crest-empty`, keystone frame | every step: input → action → outcome schematic |
| Gamify `surfaces/Gamify/GamifyView.tsx` | 8 | "Fornax MENS", "Portus Populi", "Praetor of MENS", "Schola MENS" | Play · Progress · Leaderboard → **Resume** | `urbs-polychrome-roma`, `v66-concept-diegetic-urbs-simulator` | Fornax MENS → "Training forge"; Portus Populi → "Shared compute port" (crest keeps Latin) |
| LudusSandbox `gamify/LudusSandbox.tsx` | 29 | densest cloud in the app; "IV·MENS", "Speculum Diff Loupe" | Build · Simulate · Compare · Exit → **Run simulation** | same | Speculum Diff Loupe → "Change magnifier" |
| ImperiumInspector `gamify/urbs/ImperiumInspector.tsx` | 28 | 28 buttons in one inspector | Overview · Edit · Danger zone (drawer) → **Apply** | `closeup-architrave-tablet` | Imperium → "City inspector" |

### D2 Agent Operations (Tier B)
| Screen | Btn | Baseline | Clusters → CTA | Art | Copy |
|---|---|---|---|---|---|
| Flow `Flow/AgentFlow.tsx` | 0 | zero Roman refs; generic canvas | Inspect · Filter → none (read view) | pilaster dividers, `NodeArchHeader` | — |
| Tasks `Tasks/TasksView.tsx` | 5 | 2 raw tables | Create · Filter · Bulk → **New task** | DataTable frieze header | — |
| Mesh `Mesh/MeshView.tsx` | 0 | zero Roman refs | Inspect → none | `monument-portus-mesh` crest | "Mesh" → "Connected machines" |
| Sub-Agents `SubAgents/SubAgentsView.tsx` | 0 | zero Roman refs; "Vox Concilium" toasts | Spawn · Watch → **Start helper agent** | `monument-pantheon-orchestrator` crest | Concilium → "Agent council" |
| GSD `Gsd/GsdStudioView.tsx` | 10 | `<div onClick>`:238; acronym label | Plan · Execute · Verify → **Run next step** | `v100-concept-command-studio` | GSD → "Project plans" (crest: GSD) |
| Runs `Runs/RunsView.tsx` | 1 | 2 tables, one themed file | Filter · Inspect → none | DataTable | — |
| Needs You `NeedsYou/NeedsYouSurface.tsx` | 7 | 1 table | Approve · Reply · Snooze → **Handle next** | keystone focal frame | — |
| Approvals `Approvals/ApprovalsView.tsx` | 4 | 1 table | Approve · Reject (+reason) → **Approve** | `roman-emerald-laurel-seal` | — |
| Policies `Policies/PoliciesView.tsx` | 10 | thin theme | Rules · Test · History → **Add rule** | `v83-frieze-entablature` | — |

### D3 Knowledge & Publishing (Tier B)
| Screen | Btn | Baseline | Clusters → CTA | Art | Copy |
|---|---|---|---|---|---|
| Research `Research/ResearchView.tsx` | 37 | largest button cloud in app | Ask · Sources · Draft · Publish (drawer) → **Start research** | `v81-concept-scientia-research`, `v102-backdrop-observatory` | "Promote to Scientia Publication" → "Send to peer review" |
| Findings `Scientia/ScientiaSurface.tsx` | 1 | label OK, crest jargon | Review · Publish → **Review finding** | `v102-frieze-library` | Scientia → crest only; tooltip "Latin for knowledge" |
| Publications `Publications/PublicationsView.tsx` | 12 | thin theme | Draft · Review · Release → **Publish** | `v101-frieze-command-scriptorium` | — |
| Discovery `Discovery/DiscoverySurface.tsx` (key `activity`) | 3 | key/label drift | Browse · Save → none | `v79-concept-multirepo-atlas` | — |
| Memory `Memory/MemoryView.tsx` | 19 | "Codex Canon", "Codex Docs" | Search · Add · Curate → **Search memory** | `v81-concept-kb-codex`, `monument-library-knowledge` | Codex Canon → "Approved notes" |
| Search Index `VoxGraph/VoxGraphStatusPanel.tsx` | 4 | `<div onClick>`:46 | Refresh · Inspect → **Rebuild index** | frieze | — |
| CodeRabbit `CodeRabbit/CodeRabbitView.tsx` | 2 | thin theme | Review → **Request review** | frieze | — |

### D4 Models & Compute (Tier B)
| Screen | Btn | Baseline | Clusters → CTA | Art | Copy |
|---|---|---|---|---|---|
| Models `Models/ModelsView.tsx` | 1 | 3 tables; "Local / Mesh / MENS" | Choose · Compare → **Set default** | `monument-foundry-mens` | MENS → "Your trained models" |
| Training `Models/MensTrainingView.tsx` | 29 | MENS, Socrates, Oratio; big cloud | Data · Train · Evaluate · Ship → **Start training** | `v102-backdrop-foundry`, `v101-frieze-fabrica-foundry` | page title "Model training" (crest MENS) |
| Nodes `Populi/PopuliMeshBentoView.tsx` | 0 | bento; Populi | Join · Inspect → **Add a machine** | `monument-portus-mesh` | Populi → "Shared compute" |
| Voice `Oratio/OratioStudioView.tsx` | 5 | Oratio | Record · Transcribe · Settings → **Record** | `bronze-medallion-emblem` | Oratio → "Voice" (crest) |
| Market `Mercatus/Mercatus.tsx` | — | 2 tables | Browse · Install → **Install** | `aqueduct-castellum` | key Mercatus hidden |

### D5 Precision & Tooling (Tier C — no texture under text)
| Screen | Btn | Baseline | Clusters → CTA | Art | Copy |
|---|---|---|---|---|---|
| Console `Console/Console.tsx` | 4 | `--font-mono` is serif (critical for C) | Run · History → **Run** | hairline frieze only | — |
| Browser `Browser/BrowserView.tsx` + `BrowserToolbar.tsx` | 14+14 | toolbar cloud | Navigate · Capture · DevTools(menu) → none | hairline | — |
| Repository `Repository/RepositoryView.tsx` | 14 | "Fabrica automation script" aria | Browse · Diff · Automate(menu) → **Open file** | hairline | Fabrica → "Automation" |
| Catalog `Catalog/Catalog.tsx` | 0 | `<div onClick>` in `CommandCatalogForm.tsx:359`; "AI & Mens" | Search · Run → **Run command** | hairline | "AI & Mens" → "AI & models" |
| Skills `SkillsPlugins/SkillsPluginsView.tsx` | 6 | thin | Install · Configure → **Add skill** | hairline | — |
| Harness Health `HarnessHealth/HarnessHealthView.tsx` | 6 | 1 table | Check · History → **Run checks** | `monument-colosseum-harness` crest | — |
| Explorer `Explorer/ExplorerView.tsx` | 3 | "MENS Train QLoRA", "Populi Dispatch" | Browse · Filter → none | hairline | "MENS Train QLoRA" → "Fine-tune a model (QLoRA)" |
| SpeculumLoupe `gamify/urbs/SpeculumLoupePopover.tsx` | — | "Speculum Codicis" | — | — | → "Code mirror" |

### D6 Shell & Settings
| Item | Fix |
|---|---|
| `layout/Sidebar.tsx:55,63-64` | "Scientia deep research…" → "Deep research"; "Click to configure MENS training" → tooltip `what`: "Opens model training settings." Wire the 6 fallback handlers to the session API, or hide them via `RoleGuardedControl` with `disabledReason`. |
| `layout/BreadcrumbBar.tsx:26-30` | plain labels first, crest second |
| `layout/BottomStatusBarRoutingPopover.tsx` | "Prefer local MENS / Ollama" → "Prefer models on this computer" |
| `surfaces/CommandCardsView.tsx:199` | "ORATIO · VAD + ASR" → "Voice · speech detection + transcription" |
| Settings `Settings/SettingsView.tsx` (25 btn) | sections become clusters; "Visus" (`TaskPolicySection.tsx`) → "Screen review" |
| `hooks/useBackendStatus.tsx:43` | real `refresh` implementation or remove from the provider |
| Modals (ConfirmRunDialog, RunOutputDialog, DocViewerDrawer, ExplainDrawer, ShortcutSheet, Omnibar, WidgetPickerDrawer, AchievementsDrawer, SandboxReplModal, DocPublishModal, ResearchEngineDrawer, DirectPublicationDrawer, DiscoveryReview, TaskDiffDialog, MensCorpusStudioPanel) | ride with their owning screen's track; `Omnibar.tsx:462` TODO(VG-1) resolved or ticketed |
| Unverified | `surfaces/{Concilium,Matrix,DocReader}` folders are not in the router. Wave 0 confirms whether each is mounted or dead; dead ones are deleted. |

## 4. Four-state + integrity checklist (every screen)
- [ ] **Empty/first-run:** `<TeachingEmptyState>` with an input → action → outcome schematic and one CTA.
- [ ] **Active:** at most one primary CTA per region; at most 5 clusters; no 4+ loose sibling buttons.
- [ ] **Loading/streaming:** skeleton that matches the final layout (no layout shift); `aria-busy`.
- [ ] **Error/role-locked:** a plain-English cause plus a next step. Locked controls stay focusable with `aria-disabled="true"` and a tooltip `disabledReason`.
- [ ] Every control has a real handler: no `() => {}` and no `?? (() => {})` fallback rendered as clickable.
- [ ] Every clickable element is a `<button>`/`<a>`, or has `role` + `tabIndex` + Enter/Space handling.
- [ ] Every control and panel header has a `<VoxTooltip what why>`.
- [ ] Zero emoji. Zero copy matching `lint:no-ai-slop-copy`. Zero banned jargon on primary labels.
- [ ] After-capture: composite ≥ 85 and above the baseline, no open critic `major`, DOM audit defect count = 0.
