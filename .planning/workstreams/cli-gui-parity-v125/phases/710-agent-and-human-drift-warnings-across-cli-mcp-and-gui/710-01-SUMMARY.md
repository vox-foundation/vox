# Phase 710 Summary: Multi-Channel Drift Warnings & Parity Intelligence for Agents and Humans

**Plan:** `710-01-PLAN.md`  
**Status:** Complete (2026-12-25)  
**Requirements Verified:** `WARN-01`, `WARN-02`, `WARN-03`, `WARN-04`

## Artifacts Created / Modified

- `crates/vox-cli/src/commands/diagnostics/doctor/checks_standard/cli_gui_parity.rs` + `mod.rs` — Added `cli_gui_parity` `Check::new` probes for `ml-cli-surface.v1.json`, `two-way-parity-ratchet.v1.json`, and `graph-coverage.v1.json` freshness/SHA with exact regeneration hints.
- `crates/vox-cli/src/commands/ci/run_body_helpers/ssot_drift.rs` — Added `gui_cli_claims` stage (runs automatically under `pre_push.rs`'s `step_ssot_drift`).
- `crates/vox-cli/src/commands/capability_cmds.rs` — Enriched `vox explain --json` with `execution_profile` and `parity_warnings` (handles both `cli.path` array and string shapes) and updated `explain_json_is_explain_rows` unit test.
- `crates/vox-gui/ui/src/components/CommandCatalogForm.tsx` — Guarded `handleExecute` against `interactive_tty` and `long_lived_daemon` `execution_profile` (kept `'Check Workspace'` recipe label intact).
- `crates/vox-gui/ui/src/components/surfaces/Explorer/ExplorerView.tsx` — Added `explorer-parity-strip` (`parity: vox ci gui-cli-claims`).
- `crates/vox-gui/ui/src/components/surfaces/HarnessHealth/HarnessHealthView.tsx` — Added 1-click `GUI ↔ CLI Claims Audit` (`vox ci gui-cli-claims`) card.

## Verification Outputs

- `cargo test --broker-run-timeout 900 -p vox-cli --lib -- approvals tasks status capability_cmds ssot_drift gui_cli_claims docs_cli_claims gui_coverage_gate capability_index` (`task-810` + `task-820`): **`186/186` passed**.
- Targeted Vitest suites across Phase 709 & 710: **`20/20` files, `211/211` tests passed** (including `CommandCatalogForm.test.tsx` **`6/6`**).
- `pnpm --dir crates/vox-gui/ui typecheck` (`task-784`): **0 errors** in all Phase 710 modified files.
