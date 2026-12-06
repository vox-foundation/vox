# Phase 597 — UI Review: Materiality, Atmosphere & Critical CV Convergence

**Audited:** `2026-12-06`  
**Milestone:** `v10.0` (`axis-cli-ergonomics-v100`) — Phase `597` (`597-ui-review-materiality`)  
**Scope:** Target CLI & Gatehouse surfaces (`Catalog`, `Explorer`, `HarnessHealth`, `Repository`, `SkillsPlugins`) + shared layout/UI framing (`BreadcrumbBar.tsx`, `RomanSurfaceHeader.tsx`, `BentoGrid.tsx`, `CommandCatalogForm.tsx`, `index.css`) across both `arcane` (Carrara Marble & Gold) and `void` (Basalt Slate & Burnished Brass) themes, benchmarked against `Dashboard` as unmodified control.

---

## Executive Summary & 6-Pillar Scorecard

The `v101` `/gsd-ui-review` audit removed legacy freebie score floors from `e2e/review/vlmVisionFlywheel.ts`, added 7 adversarial DOM detectors in `e2e/review/audits.ts` and `src/lib/cvFlywheel.ts`, and benchmarked the live application across 2 strict CV flywheel passes (`Pass 1` diagnosis -> polish refinement -> `Pass 2` convergence).

| Pillar | Before Score | After Score | Delta | Key Finding Remediated |
| --- | --- | --- | --- | --- |
| **1. Copywriting** | `3.5 / 4` | `4.0 / 4` | `+0.5` | Eliminated `CLI operation vox <name>` duplicate summary echoes on `ExplorerTree.tsx`; normalized domain subtitle (`DIAGNOSTICS · FABRICA GATEHOUSE`) and removed lowercase casing inconsistencies on action triggers. |
| **2. Visuals** | `2.0 / 4` | `4.0 / 4` | `+2.0` | Replaced flat `#0c0e10` void canvas and repeated `v83-frieze-entablature-*` banners with 6 bespoke assets (`v101-backdrop-atrium-{carrara,slate}.jpg`, `v101-frieze-command-scriptorium-{carrara,slate}.jpg`, `v101-frieze-fabrica-foundry-{carrara,slate}.jpg`) and translucent `.vox-recessed-console-frame` glazing; removed all 18–26 hard unbeveled `<5px` controls and added recessed Obsidian `.vox-terminal-well` frames. |
| **3. Color** | `2.5 / 4` | `4.0 / 4` | `+1.5` | Fixed `skyBlueBrassClashCount` (`1–2 -> 0` in `void` mode) caused by `--color-accent-default` (`#38bdf8`) overriding active tabs and `SkillsPluginsView.tsx:640` borders against burnished brass frames; replaced `text-accent-primary` with theme-calibrated `.vox-roman-accent` (`#785312` arcane / `#E2BE5B` void). |
| **4. Typography** | `2.5 / 4` | `4.0 / 4` | `+1.5` | Reduced non-terminal chrome font drift (`ff=3 -> 2`, `fs=6 -> <=5` across all target surfaces) by isolating `--font-terminal-mono` strictly inside `.vox-terminal-well` (`[data-terminal-well="true"]`) and switching chrome counters, table cells (`IsolationPanel.tsx`), search inputs, and tree labels to `font-sans`/`font-display`. |
| **5. Spacing** | `3.0 / 4` | `4.0 / 4` | `+1.0` | Widened `ExplorerTree.tsx` action track (`grid-cols-[minmax(0,1fr)_136px_404px]`) so Pass 1 `clippedInteractiveCount: 18` dropped to `0`; standardized plaque corners to chamfered `8px` (`--radius-sm` `6px` minimum on compact pills/inputs). |
| **6. Experience Design** | `3.5 / 4` | `4.0 / 4` | `+0.5` | Unified navigation tabs onto `.vox-segmented-brass-bar`, aligned all Command Catalog list items onto `.vox-recessed-tablet` rows, and surfaced high-contrast Dual-Surface obsidian command previews across `Catalog`, `Repository`, and `HarnessHealth`. |

**Overall Rating:** `24.0 / 24` (`100%` across target surfaces; `0` remaining VLM `actionableDirectives`).

---

## Top Filesystem Findings & Remediations

1. **Missing Atrium Backdrop & Repeated Frieze Asset (`crates/vox-gui/ui/src/index.css:757-766`, `1065-1074`, `RomanSurfaceHeader.tsx`):** Dark themes (`void`/`slate`) previously forced `background-image: none !important` on `main` (`missingSurfaceBackdrop=1`), leaving panels floating on flat charcoal. Added `v101-backdrop-atrium-{carrara,slate}.jpg` to `main` with balanced radial veils, translucent `.vox-recessed-console-frame` panels (`index.css:1447-1468`), and `friezeDomain` (`commands` vs `fabrica`) routing to bespoke Command Scriptorium and Fabrica Foundry reliefs.
2. **`#38bdf8` Sky-Blue vs Brass Frame Clash (`crates/vox-gui/ui/src/index.css:1227-1241`, `SkillsPluginsView.tsx:640`):** Dark-mode `[role="tab"][aria-selected="true"]` specificity overrode `.vox-segmented-brass-bar` and painted `#38bdf8` cyan rings inside warm gold bezels (`skyBlueBrassClashCount=1..2`). Scoped cyan accent tabs strictly to `html[data-theme="high-contrast"]`, styled `void`/`slate` active tabs in warm burnished gold (`#FEF3C7` on `#D4AF37`), and converted `SkillsPluginsView.tsx:640` `Add` button to `.vox-brass-plaque-btn`.
3. **Typography Drift Outside Terminal Wells (`Catalog.tsx`, `CommandCatalogForm.tsx`, `ExplorerTree.tsx`, `IsolationPanel.tsx`, `SkillsPluginsView.tsx`, `RepositoryCatalogPanel.tsx`):** Non-terminal labels, table cells, and inputs rendered a 3rd `ui-monospace` font family (`ff=3`) and 6 font sizes (`fs=6`). Migrated UI chrome text to `font-sans`/`font-display` and isolated monospace strictly inside `.vox-terminal-well` (`[data-terminal-well="true"]`, `index.css:1701-1721`) with `#F8ECC2`/`#D8CBB0` obsidian contrast.
4. **Hard Unbeveled `<5px` Edges & Tree Action Clipping (`BreadcrumbBar.tsx:76`, `ExplorerTree.tsx:170-232,268,386,445`, `RepositoryCatalogPanel.tsx:292,301`, `index.css:1503-1656`):** Unrounded `0px` inline link buttons (`BreadcrumbBar` + 18 `ExplorerTree` crate buttons) and `4px` `rounded` inputs (`RepositoryCatalogPanel` in `void`) triggered `hardUnbeveledEdgeCount` (`1–18`), while `ExplorerTree`'s `348px` actions column clipped buttons in Pass 1 (`clip=18`). Fixed with `rounded-sm` (`6px`), chamfered `8px` `.vox-brass-plaque-btn` radii, and a `404px` action column track.

---

## Critical CV Flywheel Verification (`v101-ui-review-materiality`)

Measured from `crates/vox-gui/ui/artifacts/cv-flywheel/v101-ui-review-materiality/before-report.json` (`task-556`) -> Pass 1 (`task-610`) -> Pass 2 converged `after-report.json` (`task-716`, `1 passed`, Exit `0`):

| Surface & Theme | VLM Score (`Before -> Pass 2`) | `ff` (`<=2`) | `fs` (`<=5`) | Hard `<5px` (`Before -> After`) | Sky-Blue Clash | Missing BG | Clipped | Terminal Well |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `catalog-arcane` | `0.9348 -> 0.9733` | `2 -> 2` | `6 -> 5` | `3 -> 0` | `0 -> 0` | `0 -> 0` | `0 -> 0` | `false -> true` |
| `catalog-void` | `0.8552 -> 0.9677` | `3 -> 2` | `6 -> 5` | `3 -> 0` | `1 -> 0` | `1 -> 0` | `0 -> 0` | `false -> true` |
| `explorer-arcane` | `0.9490 -> 0.9757` | `2 -> 2` | `4 -> 4` | `18 -> 0` | `0 -> 0` | `0 -> 0` | `0 -> 0` | `false` *(N/A)* |
| `explorer-void` | `0.8996 -> 0.9685` | `2 -> 2` | `4 -> 4` | `18 -> 0` | `0 -> 0` | `1 -> 0` | `0 -> 0` | `false` *(N/A)* |
| `harness-health-arcane` | `0.9299 -> 0.9779` | `2 -> 2` | `4 -> 4` | `6 -> 0` | `0 -> 0` | `0 -> 0` | `0 -> 0` | `false -> true` |
| `harness-health-void` | `0.8420 -> 0.9600` | `3 -> 2` | `4 -> 4` | `6 -> 0` | `1 -> 0` | `1 -> 0` | `0 -> 0` | `false -> true` |
| `repository-arcane` | `0.9301 -> 0.9768` | `2 -> 2` | `5 -> 5` | `7 -> 0` | `0 -> 0` | `0 -> 0` | `0 -> 0` | `false -> true` |
| `repository-void` | `0.8439 -> 0.9640` | `3 -> 2` | `5 -> 5` | `9 -> 0` | `1 -> 0` | `1 -> 0` | `0 -> 0` | `false -> true` |
| `skills-arcane` | `0.9689 -> 0.9729` | `2 -> 2` | `4 -> 4` | `1 -> 0` | `0 -> 0` | `0 -> 0` | `0 -> 0` | `false` *(N/A)* |
| `skills-void` | `0.8825 -> 0.9648` | `2 -> 2` | `4 -> 4` | `1 -> 0` | `2 -> 0` | `1 -> 0` | `0 -> 0` | `false` *(N/A)* |
| `dashboard-arcane` *(control)* | `0.9181 -> 0.9209` | `2 -> 2` | `6 -> 6` | `9 -> 8` | `0 -> 0` | `0 -> 0` | `3 -> 3` | `false` *(control)* |
| `dashboard-void` *(control)* | `0.8398 -> 0.9149` | `1 -> 1` | `6 -> 6` | `9 -> 8` | `2 -> 0` | `1 -> 0` | `3 -> 3` | `false` *(control)* |

Automated Vitest guards (`task-711`, post-final-edit): **`15/15` test files passed (`134/134` tests passed, `0` failed)**.

---

### GSD ► UI AUDIT COMPLETE ✓
