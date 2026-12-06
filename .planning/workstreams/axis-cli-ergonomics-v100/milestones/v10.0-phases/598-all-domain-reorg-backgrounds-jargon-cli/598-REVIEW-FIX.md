---
phase: 598
status: resolved
reviewed_ref: 598-REVIEW.md
fixed_at: 2026-12-06
critical_fixed: 5
warning_fixed: 9
info_addressed: 4
---

# Phase 598 — Code Review Fixes (`598-REVIEW-FIX`)

All `5` Critical and `9` Warning findings plus `Info` drift/terminology items identified in `598-REVIEW.md` have been remediated in `/tmp/vox-v100-ship` (`feat/v10.0-axis-cli-ergonomics`), with non-`v10.1` changes mirrored back to `/Users/brbrainerd/dev/vox`.

## Critical Remediations

1. **`CRIT-01` (`HarnessHealthView.tsx`, `tauriMock.ts`):** Replaced invalid `['mens', 'learner']` (`--window` + duplicated key emission) with verified `['learner', 'run']` (`--repo-root . --snapshot-id session-${learnerWindow}` passed solely via `__argv`) and updated UI copy (`Vox Session Learner`) and mock fixture.
2. **`CRIT-02` (`RepositoryView.tsx`):** Fixed unsafe `['deploy'], ['status']` (which bound positional `environment = "status"` with `dry_run: false`) to `['deploy'], ['--dry-run']`, replaced `['py'], ['check']` -> `['py', 'doctor']`, `['lock']` -> `['lock'], ['--locked']`, replaced invalid `container status` / bare `repair` probes with `['ci', 'ssot-drift']` and `['audit', 'arch']`, and defaulted the `.vox` script runner to existing `scripts/setup.vox` (removing non-existent `scripts/check.vox`).
3. **`CRIT-03` (`CommandCatalogForm.tsx`, `tauriMock.ts`):** Checked `arg.value_kind === 'count'` before `!arg.takes_value` in `argControl` so Rust `clap::ArgAction::Count` args (`takes_value: false`) render numeric inputs instead of checkboxes; removed `(cmd.tier as string) === 'alias'` cast in `isAliasMirror`; restricted `tauriMock.ts` catalog entries strictly to schema `CatalogTier` (`recommended` / `advanced`) and `ArgValueKind` (`flag` / `value`) literals.
4. **`CRIT-04` (`CommandCatalogForm.tsx`):** Fixed `WORKFLOW_RECIPES` (`check-ws` -> positional `rawArgs: 'scripts/setup.vox'`, `deploy-stat` -> `{ 'dry-run': true }`, `container-bld` -> `['container', 'build']`, `db-status` -> `['db', 'status']`).
5. **`CRIT-05` (`index.css`):** Scoped `.vox-terminal-well :is(...)` and `.vox-roman-chip` color rules with `:not([class*="text-status-"])` so `text-status-ok`, `text-status-warn`, and `text-status-error` retain semantic styling.

## Warning & Info Remediations

- **`WARN-01` (`index.css`):** Added `:not(.vox-segmented-brass-bar > *)` to `html[data-theme="high-contrast"]` active tab rules and added `high-contrast` token coverage for `.vox-recessed-console-frame`, `.vox-recessed-tablet`, `.vox-brass-plaque-btn`, `.vox-segmented-brass-bar`, `.vox-roman-accent`, and `.vox-roman-chip`.
- **`WARN-02` & `WARN-03` (`CommandWorkspaceNav.tsx`, `Catalog.tsx`, `SkillsPluginsView.tsx`, `ExplorerView.tsx`):** Extracted shared semantic `<nav>` switcher `<CommandWorkspaceNav>` with `aria-current="page"` and uniform labels (`Command Studio`, `Skills & Plugins`, `Capability Matrix`); replaced dangling `aria-labelledby="explorer-title"` on `ExplorerView` with `aria-label="Capability Explorer"`.
- **`WARN-04` (`ExplorerTree.tsx`):** Enabled `overflow-auto` horizontal scrolling and responsive `narrow` column templates on the virtualized treegrid header and rows.
- **`WARN-05` & `WARN-06` (`audits.ts`, `v100-axis-cli-ergonomics-flywheel.spec.ts`):** Added `jargonLeakCount`, `surfaceBackdropAsset`, and `surfaceDomain` to `DomQualityReport`; stopped swallowing Axe errors (`999` sentinel + error log); added explicit `main[data-view=...]` & `[data-catalog-path]` waits; and failed explicitly when `CV_STAGE=after` runs without `before-metrics.json`.
- **`WARN-07` (`CommandCatalogForm.tsx`):** Awaited `navigator.clipboard.writeText` inside `try/catch` with unmount-safe timer cleanup and moved `initialPath` `scrollIntoView` into a post-render `useEffect`.
- **`WARN-08` (`HarnessHealthView.tsx`):** Split `gateOutput` into isolated per-tab `gateOutputs` (`audits` / `learner`) with request-token & mounted cancellation guards.
- **`WARN-09` (Tests):** Extended `navigation.test.ts`, `CommandCatalogForm.test.tsx`, `HarnessHealthView.test.tsx`, and `RepositoryView.test.tsx` to cover `surfaceDomainForView`, `argControl` count/flag handling, task recipes, alias toggle, clipboard preview, `vox learner run`, isolated tab outputs, safe `lock --locked`/`deploy --dry-run` probes, and the `scripts/setup.vox` runner.
- **`INFO-01` & `INFO-02`:** Replaced remaining `OpenWiki` / `Clavis` display jargon in `RepositoryCatalogPanel.tsx`, `ExplorerView.tsx`, and `SettingsView.tsx` with `Project Wiki` / `Vox Secrets Vault`; aligned `docs/src/architecture/axis-cli-ergonomics-and-surface-consolidation-research-2026.md` with the 12 shipped task recipes, Phases 593–598 deliverables, and `0.90` threshold.
