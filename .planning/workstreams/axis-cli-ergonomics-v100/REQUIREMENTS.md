# Requirements: Milestone v10.0 (`axis-cli-ergonomics-v100`)

**Workstream:** `.planning/workstreams/axis-cli-ergonomics-v100/`
**Phases:** `591–598` (`32` requirements, verified `2026-12-06`)

## Phase 591 — Pre-Overhaul Baseline & Concept Art Plate Architecture
- [x] **CONCEPT-01**: Capture genuine dual-theme (`arcane` + `void`) `CV_STAGE=before` Playwright screenshots and pixel/DOM baselines for `catalog`, `explorer`, `harness-health`, `repository`, `skills`, and `dashboard`.
- [x] **CONCEPT-02**: Generate 4 Romanesque (`carrara`) and Minimalist Slate (`slate`) architectural Concept Art plates (`command-studio` and `fabrica-gatehouse`) via `image-generator` with zero emojis and clear visual hierarchy.
- [x] **CONCEPT-03**: Critically inspect all 4 Concept Art plates visually and wire them into `crates/vox-gui/ui/e2e/review/vlmVisionFlywheel.ts`.
- [x] **CONCEPT-04**: Author and lint `docs/src/architecture/axis-cli-ergonomics-and-surface-consolidation-research-2026.md` (`vox-doc-pipeline --lint-only` exit 0).

## Phase 593 — Navigation Compression, Orphan Remediation & Sidebar Polish
- [x] **NAV-DEDUP-01**: Register `harness-health` under `workspace` in `PARENT_CHILD_MAP` and `CHILD_ORDER_BY_PARENT.workspace` in `navigation.ts` without breaking `navigation.test.ts` contracts.
- [x] **NAV-DEDUP-02**: Provide a 1-click unified navigation switcher across `Command Studio` (`catalog`), `Skills & Plugins` (`skills`), and `Capability Matrix` (`explorer`).
- [x] **NAV-DEDUP-03**: Eliminate header and footer text truncation (`AXIS Studio`, compact `Axis · v0.6.0`) in `Sidebar.tsx`.
- [x] **NAV-DEDUP-04**: Preserve accessible child disclosure in `Sidebar.tsx` (`peekedParent` expansion with `sr-only` discipline on default render so `Sidebar.test.tsx` and `audits.ts` `duplicateControlGroupCount === 0` both pass).

## Phase 594 — Zero-Memorization Command Studio & Deduplicated Explorer
- [x] **CMD-STUDIO-01**: Vertically compress `Catalog.tsx` by removing the redundant 3-card `BentoGrid` (`emerald-300` leak) and folding summary counts into header gauges.
- [x] **CMD-STUDIO-02**: Upgrade `CommandCatalogForm.tsx` with 6 1-click Workflow Recipes, domain category filter pills, and default hiding of `ars`/`ext` alias mirrors (`Clean (N hidden)` toggle).
- [x] **CMD-STUDIO-03**: Add progressive disclosure for advanced flags (`<Collapsible>`), recent invocation replay chips, `Copy CLI`, and `Open Console` handoff while eliminating dark-cream hex leaks (`#F3E5AB`, `#C8B99E`, `#D4AF37`).
- [x] **CMD-STUDIO-04**: Upgrade `ExplorerView.tsx`, `ExplorerRail.tsx`, and `ExplorerTree.tsx` with bounded domain rail scrolling (`max-h-[calc(100vh-250px)]`), stripped markdown backticks (`rawBacktickCount === 0`), and `>= 11px` action buttons (`smallFont: 54 -> 0`); enrich `tauriMock.ts` catalog fixture (24 commands).

## Phase 595 — Workspace Fabrica Script Runner & Unified Audit / Learner Gatehouse
- [x] **FAB-WORK-01**: Fix `IsolationPanel.tsx` horizontal table wrapper padding and remove digital color leaks.
- [x] **FAB-WORK-02**: Upgrade `RepositoryView.tsx` with segmented lanes (`All`, `Health & Check`, `VCS & Diff`, `.vox Scripts`, `Packages & Deploy`) and fix `void` banner contrast while preserving all existing probe/isolation controls.
- [x] **FAB-WORK-03**: Build a zero-memorization `.vox` script & tier runner (`Fast (--interp)`, `Standard`, `Native (--mode script)`) with script presets (`scripts/check.vox`, `scripts/setup.vox`, `scripts/sync-superpowers-skills.vox`).
- [x] **FAB-WORK-04**: Add 1-click workflow cards for `vox lock`, `vox sync`, `vox py check`, and `vox deploy status`.
- [x] **AUDIT-LEARN-01**: Remove the duplicate `<h2>Harness Health</h2>` + duplicate status pill strip in `HarnessHealthView.tsx` while updating `aria-label` so Axe stays `0`.
- [x] **AUDIT-LEARN-02**: Gate `{emptyDeck}` in `HarnessHealthView.tsx` strictly to `!runs || runs.length === 0`.
- [x] **AUDIT-LEARN-03**: Add `Static Audits & CI Gates` tab running `vox audit code|arch|retirement|effort`, `vox ci ssot-drift|command-sync|capability-index`, and `vox secrets doctor` inline.
- [x] **AUDIT-LEARN-04**: Add `Session Learner` tab driving `vox mens learner` trajectory compaction across `24h` / `7d` / `30d` windows with semantic tokens and `>= 11px` controls.

## Phase 596 — Verification, Dual-Theme CV Flywheel Convergence & Inline Before/After Audit
- [x] **CV-VERIFY-01**: Pass all targeted Vitest suites (`13` files, `120` tests passed in `task-448`).
- [x] **CV-VERIFY-02**: Pass dual-theme (`arcane` + `void`) `CV_STAGE=after` Playwright CV Flywheel (`task-453`: `12/12` records passed, `vlmOverallScore >= 0.9449`, `visualAfterScore >= 0.9120`, `0` axe/overflow/clipping/contrast/backtick/duplicate defects on all 10 target captures).
- [x] **CV-VERIFY-03**: Visually inspect `before` and `after` screenshots plus Concept Art plates via `read_file`.
- [x] **CV-VERIFY-04**: Publish walkthrough artifact (`v100_axis_cli_ergonomics_walkthrough.md`) and inline comparisons.

## Phase 598 — All-Surface Architectural Reorganization, Text-Free Domain Backdrops, Plain-English De-Jargonization & CLI Gap Closure
- [x] **REORG-01**: Partition all `33` `SURFACE_REGISTRY` surfaces into 5 architectural domains (`scriptorium`, `foundry`, `library`, `observatory`, `forum`) via `surfaceDomainForView` in `navigation.ts` and `data-surface-domain` on `<main>` in `AppShell.tsx`.
- [x] **REORG-02**: Expand `RomanSurfaceHeader.tsx` and `index.css` frieze routing to serve distinct relief banners per domain (`commands`, `fabrica`, `scientia`, `compute`, `imperium`) in both `arcane` and `void`, including `Dashboard.tsx`.
- [x] **ART-NOTEXT-01**: Generate 12 strictly text-free architectural room backdrops and header relief friezes (6 domain backdrops + 6 domain friezes in Carrara & Slate) and visually verify zero letters/numbers/runes via `read_file`.
- [x] **ART-NOTEXT-02**: Wire domain-specific backdrops into `main[data-surface-domain=...]` with calibrated translucent panel glazing so architectural depth reads cleanly behind all surfaces in both light and dark modes.
- [x] **JARGON-01**: Detect and eliminate opaque technical jargon & Latin leaks (`jargonLeakCount === 0`) across `<RomanSurfaceHeader>` and primary surface controls (`Catalog`, `CommandCatalogForm`, `Explorer`, `Repository`, `HarnessHealth`, `Skills`, `Memory`, `Research`, `Scientia`, `Models`, `Console`, `Populi`, `Oratio`, `Mercatus`, `Settings`, `Dashboard`).
- [x] **CLI-GAP-01**: Expand `CommandCatalogForm` Quick Task Recipes from 6 to 12 across `Core`, `Quality`, and `Deploy & Env`, add `doctor`/`deploy`/`container`/`db`/`graph`/`pm`/`repair`/`telemetry` mock entries in `e2e/lib/tauriMock.ts`, and add `vox doctor`/`vox container status`/`vox repair` + `vox ci pre-push` cards in `RepositoryView` & `HarnessHealthView`.
- [x] **CV-V102-01**: Capture genuine dual-theme `CV_STAGE=before` and multi-pass `CV_STAGE=after` Playwright screenshots across all 5 architectural domains (`catalog`, `explorer`, `repository`, `harness-health`, `memory`, `models`, `settings`, `dashboard` × `arcane`/`void` = `16` captures).
- [x] **CV-V102-02**: Publish `598-UI-REVIEW.md`, update milestone docs (`ROADMAP.md`, `STATE.md`, `state.json`, `VERIFICATION-SUMMARY.md`), update `v100_axis_cli_ergonomics_walkthrough.md`, and present inline before/after comparisons.
