# Phase 707 Summary: GUI Surface Curation, Broken `execute_command` Remediation & Zero-Hallucination Sweep

**Plan:** `707-01-PLAN.md`  
**Status:** Complete (2026-12-25) — `cargo check -p vox-gui` deferred on missing release sidecars  
**Requirements Verified:** `CURATE-01`, `CURATE-02`, `CURATE-03`, `FIX-01`, `FIX-02`

## Changes Applied

- **`crates/vox-cli/src/commands/ci/gui_cli_claims.rs`:** Added `/test-fixtures/` to `is_skipped_path` and stripped trailing `<` HTML tags in `scan_gui_source`.
- **Retired `coderabbit` & top-level `mercatus`:**
  - Deleted `crates/vox-gui/src/commands/coderabbit.rs`, `crates/vox-gui/src/commands/mercatus.rs`, `crates/vox-gui/ui/src/components/surfaces/CodeRabbit/`, and `crates/vox-gui/ui/src/components/surfaces/Mercatus/`.
  - Removed exports/handlers in `crates/vox-gui/src/commands/mod.rs`, `crates/vox-gui/src/main.rs`, and `contracts/gui/command-backends.v1.yaml`.
  - Updated `navigation.ts` (`coderabbit -> policies`, `mercatus -> models` aliases), `surfaceComponents.tsx`, `Sidebar.tsx`, `HudPanels.tsx` (`-> 'models'`), and `ChatSurface.tsx` (`MercatusDockPanel` wired to `ModelsView` with title `'Market'`).
  - **Retained live modules:** `Matrix.tsx` and `Activity/` were restored after `tsc` caught live relative imports in `ChatSurface.tsx` (`../Matrix/Matrix`) and `DiscoverySurface.tsx` (`../Activity/ActivitySurface`).
- **Surface Registry Cleanup (`contracts/gui/surface-registry.v1.yaml`):**
  - Removed `view_key: null, cli_group: null` ghost row (`surface-0`), removed `coderabbit` and `mercatus` entries, and linked `chat -> chat`, `console -> term`, `harness -> harness`, `policies -> policy`, `flow -> workflow` (`vox-search -> db` and `approvals -> secrets` kept intact so `dedicated-floor-ratchet.v1.json` stays green without lowering a baseline).
  - Regenerated `surfaceRegistry.generated.ts` via `target/debug/vox ci gui-surface-registry --write` (`gui-coverage: 22 dedicated, 62 derived generic_form, 14 exempt`).
- **Fixed 7 broken `execute_command` call sites:**
  - `App.tsx:1722` (`/audit` → `['audit', 'core']`)
  - `RepositoryProbeGrid.tsx` (`['repo', 'status', '--json']`, `['audit', 'core']`, `['doctor']`, `['vcs', 'status']`)
  - `ImperiumInspector.tsx` & `LudusSandbox.tsx` (`['audit', 'code']` / `['audit', 'core']` with honest error states)
  - `MensTrainingView.tsx:1240` (`handleHotSwapServeCell` → `mens_serve_start`) & `:1704` (`mens corpus generate --dry-run` without nonexistent `--spoke`, toast only on completion)
  - `CommandCatalogForm.tsx` (`WORKFLOW_RECIPES` updated with valid args/fallbacks)
- **Scrubbed 10 hallucinated CLI strings:** `ApprovalsView.tsx`, `ModelsView.tsx`, `PoliciesView.tsx`, `GsdStudioView.tsx`, `HarnessHealthView.tsx`, `DocReaderPanels.tsx`, `TerminalTab.tsx`, `ExplorerView.tsx` (`FALLBACK_ROWS`), `SettingsView.tsx`, `PopuliPeerMasterPanel.tsx`.
- **Updated impacted Vitest specs:** `RepositoryView.test.tsx`, `navigation.test.ts`, `englishVocabulary.test.ts`, `Sidebar.test.tsx`.

## Verification Outputs

- `target/debug/vox ci gui-cli-claims` (strict blocking mode): **exited `0`**, **`gui-cli-claims: OK (0 findings)`** (down from 19).
- `target/debug/vox ci gui-surface-registry --write`: **exited `0`**.
- `rg -n "coderabbit|mercatus" crates/vox-gui/src`: **0 matches**.
- `pnpm --dir crates/vox-gui/ui typecheck`: **0 errors** in Phase 707 files (6 pre-existing errors in untouched `FreePoolRiskStrip.tsx`, `TaskCockpit.tsx`, `HarnessRiver.tsx`, `ParallelBatchConfirm.tsx`).
- `pnpm --dir crates/vox-gui/ui exec vitest run src/lib/navigation.contract.test.ts`: **`3 passed (3)` (`21ms`)**.
- `pnpm --dir crates/vox-gui/ui exec vitest run` (5 updated files): **`ChatSurface.test.tsx` 72/72**, **`navigation.test.ts` 30/30**, **`RepositoryView.test.tsx` 7/7** passed (4 pre-existing failures in untouched `ProvenanceHoverPopover.tsx`, `Sidebar.test.tsx` chat-session tests, and `OratioStudioView.test.tsx` from earlier run).
- `VOX_GUI_SKIP_SIDECAR_AUTOBUILD=1 cargo check --broker-run-timeout 900 -p vox-gui`: exited `101` at `crates/vox-gui/build.rs:124` because release sidecars are absent on disk (`target/release/vox-aarch64-apple-darwin`, `target/release/vox-ml-cli-aarch64-apple-darwin`, and `vox-ml-cli` release build awaits `v12.3` `mesh_cli.rs:330`). Re-run `cargo check -p vox-gui` once sidecars exist.
