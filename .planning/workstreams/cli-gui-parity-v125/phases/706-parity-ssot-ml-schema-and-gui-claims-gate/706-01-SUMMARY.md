# Phase 706 Summary: Two-Way Parity SSOT, `vox-ml-cli` Deep Schema Export & `gui-cli-claims` Gate

**Plan:** `706-01-PLAN.md`  
**Status:** Complete (2026-12-25)  
**Requirements Verified:** `SSOT-01`, `GATE-01`, `GATE-02`, `GATE-03`, `GATE-04`

## Artifacts Created / Modified

- `crates/vox-ml-cli/src/main.rs` — Added `export-surface` (`collect_ml_surface`) + unit test `collect_ml_surface_captures_mens_corpus_generate_without_spoke`.
- `contracts/cli/ml-cli-surface.v1.json` — Exported `1,759` lines via `cargo run --broker-run-timeout 900 -p vox-ml-cli --features mens-base,gpu,oratio -- export-surface --out contracts/cli/ml-cli-surface.v1.json`. Verified `"mens corpus generate"` has `long_flags: ["dry-run", "force-regen", "output"]` (no `--spoke`).
  - **Follow-up note:** `populi` and `mesh` export was omitted in this pass because parallel `v12.3` workstream currently has a pre-existing compile error in `crates/vox-ml-cli/src/commands/mesh_cli.rs:330` (`p.id` → `p.endpoint_id` on `PeerEntry`). Re-run with `--features mens-base,gpu,oratio,populi` once `v12.3` fixes line 330.
- `crates/vox-cli/src/commands/ci/docs_cli_claims.rs` — Added `ML_SURFACE_REL`, `merge_ml_surface_from_json`, `required_positionals`, ML-aware `is_delegated` validation, and unit test `merged_ml_surface_rejects_unknown_mens_flag`.
- `crates/vox-cli/src/commands/ci/gui_cli_claims.rs` — Implemented `vox ci gui-cli-claims [--report-only] [--json]` scanning `crates/vox-gui/ui/src/**/*.{ts,tsx}` and `crates/vox-gui/vox_src/**/*.vox`, including `cli_claim_bare_positional` detection (`vox check run`, `vox check workspace`) and `execute_command` / `executeCommand` profile, flag, and missing-positional checks.
- `crates/vox-cli/src/commands/ci/mod.rs`, `crates/vox-cli-ci/src/cmd_enums.rs`, `crates/vox-cli/src/commands/ci/run_body.rs` — Wired `CiCmd::GuiCliClaims`.
- `crates/vox-cli/src/command_catalog.rs` — Added `ExecutionProfile` (`Oneshot`, `InteractiveTty`, `LongLivedDaemon`, `StdinSecret`) and `classify_execution_profile`.
- `crates/vox-cli/src/commands/ci/gui_coverage_gate.rs` + `tests.rs` — Added `is_generic_form_safe`, `effective_tier_for_group`, and unit test `non_oneshot_groups_do_not_auto_promote_to_generic_form`.
- `crates/vox-cli/src/commands/ci/capability_index/ratchet.rs` — Added `TWO_WAY_PARITY`, `unpaired_mcp_ids`, and unit test `unpaired_mcp_ids_collects_mcp_only_tools`.
- `contracts/capabilities/two-way-parity-ratchet.v1.json` — Recorded baseline `max_unresolved: 397`.
- `contracts/gui/command-backends.v1.yaml` — Documented optional `parity_disposition` classification comment.

## Verification Outputs

- `cargo test --broker-run-timeout 900 -p vox-cli --lib -- docs_cli_claims gui_cli_claims gui_coverage_gate capability_index` (`task-422`): `152 passed; 1 failed` (the expected `vox check run` bare-positional gap in `gui_cli_claims`).
- After adding `cli_claim_bare_positional` in `gui_cli_claims.rs` and positive `vox check examples/hello.vox` test:
  - `cargo test --broker-run-timeout 900 -p vox-cli --lib -- gui_cli_claims` (`task-434`): **`test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 677 filtered out; finished in 0.01s`**
- Live baseline scan `cargo run --broker-run-timeout 900 -p vox-cli -- ci gui-cli-claims --report-only` (`task-443`): exited `0`, **`gui-cli-claims: 19 finding(s)`**:
  1. `LudusSandbox.tsx:2317` `vox check --crate` (`executeCommand_invalid`)
  2. `LudusSandbox.tsx:2328` `vox test --crate` (`executeCommand_invalid`)
  3. `ApprovalsView.tsx:349` `vox approvals list --mode` (`cli_claim`)
  4. `TerminalTab.tsx:379` `vox status --json</div>` (`cli_claim`) — also note minor HTML-tag trim improvement for Phase 707
  5. `TerminalTab.tsx:383` `vox run</div>` (`cli_claim`)
  6. `ExplorerView.tsx:142` `vox check run` (`cli_claim_bare_positional`)
  7. `ExplorerView.tsx:194` `vox orchestrator route` (`cli_claim`)
  8. `ExplorerView.tsx:220` `vox db query` (`cli_claim`)
  9. `ExplorerView.tsx:246` `vox secrets resolve` (`cli_claim`)
  10. `ExplorerView.tsx:272` `vox mesh dispatch` (`cli_claim`)
  11. `GsdStudioView.tsx:352` `vox gsd status` (`cli_claim`)
  12. `HarnessHealthView.tsx:297` `vox harness eval --live</code>` (`cli_claim` — minor HTML-tag trim improvement for Phase 707)
  13. `HarnessHealthView.tsx:582` `vox harness eval --live</code>` (`cli_claim` — minor HTML-tag trim improvement for Phase 707)
  14. `HarnessHealthView.tsx:627` `vox harness eval --spoke` (`cli_claim`)
  15. `MensTrainingView.tsx:1240` `vox mens serve` (`execute_command_profile`, `LongLivedDaemon`)
  16. `MensTrainingView.tsx:1704` `vox mens corpus generate --spoke` (`execute_command_invalid`)
  17. `ModelsView.tsx:159` `vox models set` (`cli_claim`)
  18. `src/test-fixtures/capabilityIndexFixture.ts:110` `vox mesh status` (add `/test-fixtures/` to `is_skipped_path` in Phase 707)
  19. `src/test-fixtures/capabilityIndexFixture.ts:111` `vox mesh gpu` (add `/test-fixtures/` to `is_skipped_path` in Phase 707)
