---
title: "Vox Axis CLI-to-GUI Ergonomics, Surface Consolidation & Progressive Disclosure Study (2026)"
description: "Empirical study of vox-cli commits, Rust/TS LoC, 1,058 CLI operations, and 33 Vox Axis surfaces identifying deduplication, vertical compression, categorization, and zero-memorization GUI workflows."
category: "Architecture SSOTs"
status: "research"
topic: "desktop-app"
domain: "gui"
authorship: "llm-generated"
authorship_model: "Gemini 4 Carbon"
training_eligible: false
code_anchors:
  - "crates/vox-cli/src/lib.rs"
  - "crates/vox-cli/src/command_catalog.rs"
  - "crates/vox-gui/ui/src/lib/navigation.ts"
  - "crates/vox-gui/ui/src/components/layout/Sidebar.tsx"
  - "crates/vox-gui/ui/src/components/surfaces/Catalog/Catalog.tsx"
  - "crates/vox-gui/ui/src/components/CommandCatalogForm.tsx"
  - "crates/vox-gui/ui/src/components/surfaces/Explorer/ExplorerView.tsx"
  - "crates/vox-gui/ui/src/components/surfaces/Repository/RepositoryView.tsx"
  - "crates/vox-gui/ui/src/components/surfaces/HarnessHealth/HarnessHealthView.tsx"
---

# Vox Axis CLI-to-GUI Ergonomics, Surface Consolidation & Progressive Disclosure Study (2026)

<!-- kb:summary -->
This study audits the full `vox` CLI (`1,330` commits, `152,581` Rust LoC across `vox-cli*` and `vox-ml-cli`, `1,058` cataloged operations across `83` groups) against the `vox-gui` Axis desktop workbench (`939` commits, `157,846` LoC, `313` IPC commands, `33` registered views). It identifies concrete coverage gaps (`61/83` CLI groups have `viewKey: null`), alias bloat (`170+` mirrored `ars`/`ext`/`gamify` paths), orphaned views (`harness-health`), redundant headers, contrast leaks, and defines Milestone `v10.0` consolidation and zero-memorization GUI workflows.
<!-- /kb:summary -->

## 1. Empirical Scale: Commits, Lines of Code & Surface Inventory

| Subsystem | Commits | Source LoC | Cataloged Operations / Routes | Primary Focus |
| --- | ---: | ---: | --- | --- |
| **Entire Workspace (`vox`)** | `7,260` | `138+` crates | `1,285` indexed capabilities (`92` groups, `17` domains) | Compiler, orchestrator, runtime, KB, MENS, GUI |
| **`crates/vox-cli`** | `1,330` (CLI crates) | `28,159` Rust LoC | `1,058` CLI ops (`654` baseline paths, `83` groups) | Compiler, `ci`, `db`, `scientia`, `audit`, `learner`, `pm`, `repo` |
| **`crates/vox-cli-{ci,core,research,review}`** | *(shared CLI)* | `62,043` Rust LoC | `191` `ci` gates, `63` `scientia`, `30` `review`/`recensio` | Pre-push, SSOT parity, doctor probes, research, CodeRabbit |
| **`crates/vox-ml-cli`** | *(shared CLI)* | `64,602` Rust LoC | `corpus` (`13.8k` LoC), `eval_gate` (`5.6k`), `mens`, `populi`, `oratio` | QLoRA training, RFT distillation, McNemar gates, mesh |
| **`crates/vox-gui` (Rust IPC + Remote TLS)** | `939` (GUI crate) | `25,936` Rust LoC | `313` Tauri IPC commands | Local `VoxDb` + daemon proxy, TOFU SPKI TLS remote gateway |
| **`crates/vox-gui/ui` (React 19 + TS)** | *(shared GUI)* | `131,910` TS/TSX LoC | `33` `SURFACE_REGISTRY` views (`77,945` LoC in `surfaces/**`) | Dual-theme Carrara & Slate UI, `VRBS ROMA`, Playwright CV flywheel |

## 2. Capability Coverage & CLI Memorization Friction

According to `contracts/reports/gui-surface-coverage.v1.json` and `ExplorerView`:

- **Dedicated Surface:** `213` capabilities (`16.6%`)
- **Generic Form (`Catalog`):** `359` capabilities (`27.9%`)
- **CLI-Only:** `341` capabilities (`26.5%`)
- **MCP-Only / Orphan:** `372` capabilities (`29.0%`)

Of the `83` top-level `cliGroup` entries in `SURFACE_REGISTRY`:

- Only `22` map to a dedicated `viewKey`.
- `61` have `viewKey: null`, forcing developers to memorize flags for daily workflows (`ci` `191` subcommands, `build`/`check`/`test`/`run`/`script`/`fmt`/`fabrica`, `graph` `18`, `pm`/`add`/`remove`/`lock`/`sync`, `py` `4`, `learner` `5`, `workflow` `5`, `container`/`deploy`, `telemetry` `15`).
- `ars` / `ext` / `gamify` / `ludus` / `openclaw` / `skill` create `170+` 4x alias duplicates inside `command_catalog`, drowning canonical verbs in `Catalog` and `Omnibar`.

## 3. Pre-Overhaul Visual & Structural Defects (Audited via Screenshots & Source)

1. **`Catalog.tsx` + `CommandCatalogForm.tsx`:**
   - Stacked triple headers (`RomanSurfaceHeader` + redundant 3-card `BentoGrid` + `COMMAND CENTER` banner) consume ~38% of vertical viewport before any interactive form appears.
   - Repeats the same 8 commands in both the left master list and the right `QUICK-SELECT COMMAND MATRIX` empty state.
   - Uses dark-mode cream hexes (`text-[#F3E5AB]`, `text-[#C8B99E]`) on Carrara light marble surfaces, causing severe readability washout.
   - Lacks task-oriented workflow presets, alias deduplication, progressive flag disclosure, `Copy CLI`, and `Open in Console`.
2. **`ExplorerView.tsx`:**
   - Clips `BUILD & DEPLOY` at the bottom of the left domain rail due to missing bounded scroll height.
   - Repeats 3 full-width action buttons (`OPEN FORM`, `EXPLAIN CAPABILITY`, `OPEN DOCS`) on every row and renders raw markdown backticks in descriptions.
   - Disconnected from `Commands › Catalog` and `Commands › Skills` in top-level navigation.
3. **`HarnessHealthView.tsx` (`cliGroup: 'audit'`):**
   - Orphaned from `PARENT_CHILD_MAP` and `CHILD_ORDER_BY_PARENT.workspace` in `navigation.ts`, leaving a dead-end breadcrumb bar with zero sibling tabs.
   - Duplicates its own `<h2>Harness Health</h2>` and status pill strip underneath `<RomanSurfaceHeader>`.
   - Renders `{emptyDeck}` unconditionally at the bottom even when active regressions are displayed (`0 active regressions in baseline` directly below a red regression alert).
   - Provides no UI for `vox audit` (`code`, `arch`, `docs`, `retirement`, `effort`), `vox ci pre-push` / `ssot-drift` / `artifact-prune`, or `v9.8` `vox learner` (`496` LoC, zero GUI coverage).
4. **`RepositoryView.tsx` + `IsolationPanel.tsx`:**
   - Clips the `AGENT` column header on the left edge of `PER-AGENT OVERRIDES`.
   - Exposes only 4 static probe buttons (`vox status`, `vox check workspace`, `vox check`, `git diff`) with no `.vox` script runner (`--interp` vs `--mode script`), no `pm` / `py` / `graph` / `deploy` controls, and no CLI preview/copy bar.
5. **`Sidebar.tsx`:**
   - Truncates `AXIS CONTRO..` and `VOX AXIS · V0.6.0+LOCAL (D..` even in wide mode.
   - Hides active non-chat parent child lists with `sr-only` unless `peekedParent === key`.

## 4. Milestone v10.0 Consolidation & Zero-Memorization Plan (`Phases 591–598`)

| Phase | Scope | Key Deliverables |
| --- | --- | --- |
| **591** | Pre-Overhaul Baseline | Dual-theme (`arcane` + `void`) Playwright CV flywheel (`v100-axis-cli-ergonomics-flywheel.spec.ts`) capturing `before` screenshots & DOM/pixel baselines |
| **592** | Romanesque & Slate Concept Art | 4 `image-generator` reference plates (`v100-concept-command-studio-{carrara,slate}.jpg`, `v100-concept-fabrica-gatehouse-{carrara,slate}.jpg`) wired into `vlmVisionFlywheel.ts` |
| **593** | Navigation & Workspace Stripping | Wire `harness-health` under `Workspace`, add unified `Commands` mode switching (`Command Studio` / `Skills & Plugins` / `Capability Matrix` via `<CommandWorkspaceNav>`), and partition all 33 surfaces into 5 architectural domains (`surfaceDomainForView`) |
| **594** | Command Studio & Explorer Deduplication | Vertical compression (`Catalog`), 12 1-click Task Recipes across `Core` / `Quality` / `Deploy & Env`, domain category pills, `ars`/`ext` alias collapsing, `<Collapsible>` advanced flags, `Copy CLI` + `Open Console`, semantic token cleanup, and scrollable/backtick-free `ExplorerView` |
| **595** | Repository Script Runner & Gatehouse | Upgrade `RepositoryView` with `.vox` script tier runner + verified read-only workspace probes (`lock --locked`, `py doctor`, `deploy --dry-run`, `ci ssot-drift`, `audit arch`) + `IsolationPanel` padding fix; upgrade `HarnessHealthView` with `Evaluations & Regressions` + `Code Audits & CI` + `Session Learning` (`vox learner run`) tabs and remove duplicate header/stale `{emptyDeck}` |
| **596–598** | All-Domain Art, Readability & CV Convergence | 12 text-free room backdrop & frieze plates, full de-jargonization pass across all primary surfaces, `vlmOverallScore >= 0.90` & `visualAfterScore >= 0.90` dual-theme convergence (`0` axe/clipping/contrast leaks), and `/gsd-code-review --fix` hardening |
