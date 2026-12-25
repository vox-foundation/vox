---
title: Vox Axis UI overhaul — Roman primitives, artwork pipeline and anti-slop spec
description: Token fixes, component contracts, art generate-critique-refine criteria, and the four static lints that gate the overhaul.
category: plan
topic: gui
domain: vox-axis
authorship: llm
authorship_model: claude-opus-5-5
---

# Roman primitives, artwork and anti-slop spec

<!-- kb:summary -->
This is the contract for Wave 0 and Wave 0.5 of the Vox Axis overhaul. It specifies token corrections
(a real monospace face, and retiring raw Tailwind zinc, sky and violet), the shared components every screen
uses, the criteria an asset must pass in the generate → critique → refine loop, and four lints:
`lint:no-emoji`, `lint:no-ai-slop-copy`, `lint:tooltip-what-why` and `lint:live-handlers-and-aria`. The
lints port vox.education's `stock-copy-rules.ts` and `zero-jargon-rules.ts`. The guiding rule is to extend the
existing `Roman*` primitives in `src/components/ui/` rather than create parallel ones.
<!-- /kb:summary -->

## 1. Tokens (edit `tokens/*.json`, then `pnpm tokens:build`; never edit `*.generated.css`)

| Change | Why |
|---|---|
| `font.mono` → `"JetBrains Mono", "SF Mono", ui-monospace, monospace` | `--font-mono` currently resolves to the Palatino serif stack, which breaks Tier C |
| Add `surface.reading.{obsidian,parchment}`: obsidian basalt-950 #0a0c0d / ink carrara-50; parchment travertine-50 #f6f1e7 / ink #2a2620 | Tier C plates; both ≥ 12:1 |
| Add `scrim.over-marble` = rgba(10,12,13,.72) dark / rgba(246,241,231,.82) light | text over art must reach 4.5:1 (WCAG AA) |
| Add `tier.{a,b,c}.frame-width` 96px / 12px / 1px | one knob per tier |
| Replace the raw `zinc-*`, `sky-400`, `violet-400` classes in `src/styles/tokens.ts` with semantic status tokens | violet/sky are the "AI SaaS" palette that §4 bans |
| Keep gold `#d4af37` for **one** focal accent per region | gold everywhere is the Roman version of the neon glow |

## 2. Component contracts (all in `src/components/ui/`, exported from the existing barrel)

| Component | Status | Contract |
|---|---|---|
| `RomanSurfaceFrame` | **new**, wraps existing `RomanSurfaceHeader` + `Backdrop` | `tier: 'A'\|'B'\|'C'`, `crest?: string` (Latin, secondary), `title: string` (plain English, required), `art?: RomanArtKey`. Tier C renders no raster behind children. |
| `MarbleColumnPilaster` | new | `side`, `variant: 'column'\|'pilaster'\|'hairline'`; decorative, so `aria-hidden`; hidden under 768px |
| `NodeArchHeader` | new | arch SVG over a section title; `as: 'h2'\|'h3'` |
| `VoxTooltip` | **extend `RomanTooltip`** (do not add a second tooltip) | `what` (required, 1 sentence, must not repeat the label's words), `why` (required, 1–2 sentences), `conceptNote?`, `disabledReason?` (required when the trigger is disabled); 300ms delay (vox.education `Tooltip.tsx`); trigger gets `aria-describedby` |
| `CapabilityCluster` | new | `intent: 'create'\|'verify'\|'automate'\|'inspect'\|'share'`, `primary?: Action`, `actions: Action[]` (more than 3 overflow into a menu). Dev-mode assert: at most one primary per region. |
| `RoleGuardedControl` | new | `allowed: boolean`, `disabledReason: string`; renders `aria-disabled` and stays focusable |
| `TeachingEmptyState` | **extend `EmptyState`** | `input`, `action`, `outcome` (three-step schematic), `cta` |
| `VisualWorkflowStepper` | new | ordered steps with state; used by Onboarding, Training, Publications |
| `InlineConceptCoach` | new | dismissible one-line plain-English explainer, stored per user; vox.education "show me around" pattern (`app/components/tour/*`) |
| `DataTable` | **restyle** | frieze header row, hairline pilaster column rules, obsidian/parchment body |

`RomanArtKey` is a typed union of the filenames in `public/assets/romanesque/`. A missing file is a type error.

## 3. Artwork pipeline (Wave 0.5)

There is no generator script in the repo today: the 79 assets were committed by hand. The pipeline is:

1. **Generate:** route through `vox_actor_runtime::llm` image capability (model-agnostic rule), or have the
   owner supply files. The prompt bans text, letters and inscriptions.
2. **Critique:** apply each gate below. Fail on any:
   - **Text/glyphs:** the VLM is asked "is there any lettering, inscription or pseudo-text?" → must answer no. Pseudo-Latin counts as a failure.
   - **Alpha edges:** composite the asset on #0a0c0d and on #f6f1e7. Edge-ring mean ΔE < 6 on both, with no rectangular halo.
   - **Symmetry:** for columns and arches, left/right mirror SSIM ≥ 0.92.
   - **Concept fidelity:** histogram similarity to the nearest `v1xx-concept-*` plate is ≥ the median of the existing library.
   - **Icons:** render at 16px and 24px. The silhouette must be recognisable (VLM names the intent correctly in 3 of 3 runs). Icons follow vox.education's ≤ 24.5px SVG rule.
   - **Weight:** each raster is ≤ 200 KB as webp, matching the frontpage budget in `docs-astro/tests/frontpage-perf-and-cv-flywheel.spec.ts`.
3. **Refine:** feed the failing gate back to step 1, at most 3 rounds, then escalate to the owner.
4. **Land:** carrara and slate pair in `public/assets/romanesque/v105-*`, then regenerate the `RomanArtKey` union.

Needed set:
- column-fluted L/R
- pilaster
- 3 arch headers
- keystone frame
- 5 cluster-intent icons
- 6 empty-state schematics (one per domain)

## 4. Anti-slop bans (lint + critic)

- **Visual:** these map to vox.education's `ai-look` critic kinds.
  - purple/indigo/cyan gradients (`gradient-cliche`)
  - three or more equal cards as the main layout (`card-grid-cliche`)
  - card-in-card nesting deeper than 2
  - outer glow `box-shadow` with blur > 16px on non-focus
  - `backdrop-blur` over text without the `scrim` token (`glass-card`)
  - pill rows with more than 6 pills (`pill-soup`)
- **Copy:**
  - port `STOCK_AI_PHRASES` from vox.education `tests/unit/stock-copy-rules.ts`, and add: robust, comprehensive ecosystem, orchestrate effortlessly, "Click to", "Allows you to"
  - Title Case on strings over 5 words
  - "Lorem ipsum"
  - percentages in fixtures that are not backed by data
- **Interaction:**
  - `onClick={() => {}}` or `?? (() => {})` on a rendered control
  - `todo!()`/`unimplemented!()` behind a UI command
  - `<div|span onClick` without `role` + `tabIndex` + key handler
  - `.catch(() => {})` on a user-initiated action (silent failure)

## 5. Static lints (`crates/vox-gui/ui/scripts/lint/*.ts`, run with `tsx`, wired into `pnpm lint`)

| Script | Rule | Start state |
|---|---|---|
| `lint:no-emoji` | `rg` range `[\x{1F300}-\x{1FAFF}\x{2600}-\x{27BF}\x{2B50}\x{2705}\x{274C}]` over `src/**/*.{ts,tsx,css}`, tests included | 11 hits → 0 in Wave 0 |
| `lint:no-ai-slop-copy` | ported `findStockPhrases` + a source-token scanner over JSX text and string props | baseline file; ratchet down only |
| `lint:tooltip-what-why` | every `<VoxTooltip>` has `what` and `why`; `what` shares no content word with the trigger label; `disabled` triggers carry `disabledReason` | ratchet |
| `lint:live-handlers-and-aria` | ts-morph AST: the interaction bans above | ratchet; ships with the Dashboard/Sidebar fixes |
| `lint:plain-primary-labels` | port the `zero-jargon-rules.ts` structure. Banned on `navLabel`, `<h1>/<h2>`, button text: MENS, Scientia, Populi, Loquela, Mercatus, Oratio, Concilium, Ludus, Socrates, Urbs, Imperium, Codex, Fabrica, Visus, Speculum, Arca, Praetor. Allowed inside a `crest` prop and inside tooltip `conceptNote`. | ratchet |

Ratchet: a baseline JSON in `contracts/gui/antislop-baseline.v1.json` holds the count per file. CI fails if any
count rises. Each wave lowers the counts for its own files to zero.

Each lint has a mutation test: plant one violation in a fixture and assert the lint fails.
