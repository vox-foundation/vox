---
phase: 598
status: issues_found
depth: thorough
files_reviewed: 38
critical: 5
warning: 9
info: 4
total: 18
audited: 2026-12-06
---

# Phase 598 — Code Review (`axis-cli-ergonomics-v100`)

**Verdict:** `REQUEST CHANGES`
**Scope:** Full `v10.0` (`axis-cli-ergonomics-v100`) delta against `origin/main` (`b715b4158`): `36` modified files + `2` newly created source/spec/doc files (`crates/vox-gui/ui/e2e/review/v100-axis-cli-ergonomics-flywheel.spec.ts` and `docs/src/architecture/axis-cli-ergonomics-and-surface-consolidation-research-2026.md`), plus asset-existence verification for all `22` `v100/v101/v102-*.jpg` plates under `crates/vox-gui/ui/public/assets/romanesque/`.

## Critical Issues (`5`)

1. **`CRIT-01`: Non-existent `vox mens learner` CLI path, invalid `--window` flag, and duplicated flag emission**
   - **File:** `crates/vox-gui/ui/src/components/surfaces/HarnessHealth/HarnessHealthView.tsx:169-174` (and `crates/vox-gui/ui/e2e/lib/tauriMock.ts:1237-1239`)
   - **Detail:** `learner` is a top-level CLI subcommand (`vox learner {export, delete, import, run}` in `crates/vox-cli/src/lib.rs:620-625` and `crates/vox-cli/src/commands/learner.rs:13-61`), not under `mens`, and does not accept `--window`. Passing both `window` and `__argv` causes `vox_cli::command_catalog::form_argv` (`crates/vox-cli/src/command_catalog.rs:468-529`) to emit `--window 7d --window 7d`.
2. **`CRIT-02`: Unsafe `vox deploy status` invocation and non-existent CLI subcommands/scripts in `RepositoryView`**
   - **File:** `crates/vox-gui/ui/src/components/surfaces/Repository/RepositoryView.tsx:51,299,317,326,335,344,379`
   - **Detail:** `['deploy'], ['status']` binds `"status"` to positional `environment` with `dry_run: false` (`DeployArgs` in `crates/vox-cli/src/cli_args.rs:480-499`); `['py'], ['check']` does not exist (`PyCmd` only has `Sync`, `Doctor`, `Bind`); `['container'], ['status']` does not exist (`ContainerAction` only has `Build`, `Run`); `['repair']` requires `file` or `--project`; `['lock']` omits `--locked`; and `scripts/check.vox` does not exist in `scripts/`.
3. **`CRIT-03`: `argControl` breaks `ArgValueKind::Count` and `tauriMock.ts` introduces non-existent `CatalogTier` / `ArgValueKind` literals**
   - **Files:** `crates/vox-gui/ui/src/components/CommandCatalogForm.tsx:28,81`, `crates/vox-gui/ui/e2e/lib/tauriMock.ts:1184,1207,1219-1256`
   - **Detail:** Checking `!arg.takes_value` before `arg.value_kind === 'count'` misclassifies Rust `clap::ArgAction::Count` args (`value_kind: 'count', takes_value: false` in `crates/vox-cli/src/command_catalog.rs:420-432`) as `'flag'` checkboxes. `tauriMock.ts` used `'optional' | 'alias'` and `'path' | 'bool' | 'choice'` instead of schema types `'recommended' | 'advanced' | 'feature_gated'` and `'flag' | 'value' | 'count'`, forcing `(cmd.tier as string) === 'alias'`.
4. **`CRIT-04`: `WORKFLOW_RECIPES` pass non-existent `--path` to `vox check` and mismatched `dry_run` key to `vox deploy`**
   - **File:** `crates/vox-gui/ui/src/components/CommandCatalogForm.tsx:56,65,66,67`
   - **Detail:** `CheckArgs` takes positional `file: PathBuf` (`long: null`), so `{ path: '.' }` produces invalid `--path .`. `DeployArgs` uses `--dry-run` (`arg.long`), so `{ dry_run: true }` never checks the checkbox. Also `container` requires subcommand `['container', 'build']`, and `['db', 'status']` inspects DB state safely unlike `['db', 'migrate']`.
5. **`CRIT-05`: `.vox-terminal-well` and `.vox-roman-chip` `!important` color rules strip semantic `text-status-*` colors**
   - **File:** `crates/vox-gui/ui/src/index.css` (`.vox-roman-chip` and `.vox-terminal-well`)
   - **Detail:** Blanket `!important` colors override `text-status-error`, `text-status-ok`, and `text-status-warn` on gate badges, exit codes, and `stderr` outputs in `CommandCatalogForm`.

## Warning Issues (`9`)

1. **`WARN-01` (`index.css`):** `html[data-theme="high-contrast"]` misses `:not(.vox-segmented-brass-bar > *)` exclusion on active tabs and lacks explicit token-backed styles for `.vox-recessed-*`, `.vox-brass-plaque-btn`, `.vox-segmented-brass-bar`, `.vox-roman-accent`, and `.vox-roman-chip`.
2. **`WARN-02` (`ExplorerView.tsx:472`):** Dangling `aria-labelledby="explorer-title"` (no matching `id="explorer-title"` rendered).
3. **`WARN-03` (`Catalog.tsx`, `ExplorerView.tsx`, `SkillsPluginsView.tsx`):** Inconsistent `role="tablist"` vs `<nav>` and mismatched `"Extensions"` label on Command workspace navigation.
4. **`WARN-04` (`ExplorerTree.tsx:263,268,386`):** Fixed `grid-cols-[minmax(0,1fr)_136px_404px]` without `narrow` adaptation or `overflow-x-auto` can clip columns on narrow viewports.
5. **`WARN-05` (`e2e/review/audits.ts:66-99`):** `DomQualityReport` interface omits `jargonLeakCount`, `surfaceBackdropAsset`, and `surfaceDomain` returned by `auditDomQualityInPage`.
6. **`WARN-06` (`e2e/review/v100-axis-cli-ergonomics-flywheel.spec.ts:166-168,261-281,320-343`):** Silent `catch { axeViolations = 0; }`, missing explicit wait for `main[data-view]` / `[data-catalog-path]` hydration after hash change, and overwriting missing `before-metrics.json` during `CV_STAGE=after`.
7. **`WARN-07` (`CommandCatalogForm.tsx:194-204,520-524`):** Unhandled clipboard promise rejection + untracked `setTimeout`, and synchronous `scrollIntoView` before `setHideAliasMirrors(false)` renders into the DOM.
8. **`WARN-08` (`HarnessHealthView.tsx:39,51-63,134,187`):** Shared `gateOutput` bleeds across `Code Audits & CI` and `Session Learning` tabs; missing stale-request token guard in `runGateCommand`.
9. **`WARN-09` (`*.test.tsx`):** Missing targeted Vitest unit tests covering `WORKFLOW_RECIPES` / domain filter / alias toggle / `<Collapsible>` / `Copy CLI` (`CommandCatalogForm`), `gateMode` tabs (`HarnessHealthView`), `.vox` script runner (`RepositoryView`), and `surfaceDomainForView` (`navigation.ts`).

## Info Items (`4`)

1. **`INFO-01`:** Residual `OpenWiki` (`RepositoryCatalogPanel.tsx:154`) and `Clavis` (`ExplorerView.tsx:113,243`, `SettingsView.tsx:676`) labels match the UI review jargon filter.
2. **`INFO-02`:** `docs/src/architecture/axis-cli-ergonomics-and-surface-consolidation-research-2026.md:84-87` drifts from the shipped diff (`6` vs `12` recipes, unshipped `Sidebar.tsx` claim in Phase 593, `0.88` vs `0.90` threshold).
3. **`INFO-03`:** `v100-axis-cli-ergonomics-flywheel.spec.ts` writes to `v102-all-domain-ui-review` directory and asserts `>= 0.90` while the architecture doc cites `0.88`.
4. **`INFO-04`:** All 22 `/assets/romanesque/v100|v101|v102-*.jpg` plates verified on disk; zero HTML/shell injection patterns found; `node scripts/ci/test-health.mjs --check` passed (`composite=55.6/100`).
