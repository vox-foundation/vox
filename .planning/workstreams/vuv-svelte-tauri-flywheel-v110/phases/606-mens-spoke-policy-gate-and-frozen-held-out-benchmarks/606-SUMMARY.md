# Phase 606 Summary: MENS Spoke Policy Gate & Frozen Held-Out Benchmarks (`SPOKE-01..02`)

- **Workstream:** `vuv-svelte-tauri-flywheel-v110` (`v11.0`)
- **Status:** Complete
- **Requirements Completed:** `SPOKE-01`, `SPOKE-02`

## Changes Implemented

1. **Automated Spoke Scope Policy Gate (`SPOKE-01`):**
   - Implemented `crates/vox-populi/src/mens/tensor/spoke_policy_guard.rs` (`#[cfg(feature = "mens")] pub mod spoke_policy_guard;` in `crates/vox-populi/src/mens/tensor/mod.rs`), validating `contracts/mens/spoke-scope-policy.v1.yaml` invariants and rejecting any profile in `mens/config/domain-profiles.yaml`, training preset in `contracts/mens/training-presets.v1.yaml`, mix file in `mens/config/mix-*.yaml`, HF hub card in `mens/config/hub-cards.yaml`, or corpus extractor targeting a `forbidden` spoke (`css`, `tailwind`, `sql`, `openapi`, `dockerfile`, `tauri-json`, `mermaid`, `visus-vlm`) or an unlisted active fine-tune spoke.
   - Corrected the `sql` owner path in `contracts/mens/spoke-scope-policy.v1.yaml` from `crates/vox-codegen/src/codegen_rust/emit/tables.rs` to the directory `crates/vox-codegen/src/codegen_rust/emit/tables`.
   - Wired `vox ci spoke-policy-guard` across `crates/vox-cli-ci/src/cmd_enums.rs`, `crates/vox-cli-research/src/ci_helpers/guards.rs`, `crates/vox-cli/src/commands/ci/{run_body.rs,run_body_helpers/mod.rs,pre_push.rs}`, `contracts/operations/catalog.v1.yaml`, `contracts/policy/policy-registry.v1.yaml`, `contracts/ci/check-targets.v1.yaml`, and `crates/vox-cli/tests/fixtures/command_catalog_paths_baseline.txt`, and corrected the `ci.syntax-k-check` `side_effect_class` typo (`reads_only` -> `read_only`) in `contracts/operations/catalog.v1.yaml`.

2. **Three Oracle-Verified & Frozen Held-Out Benchmark Suites (`SPOKE-02`):**
   - Created `crates/vox-corpus/src/corpus/v11_heldout_suites.rs` (exported via `crates/vox-corpus/src/corpus/mod.rs`) and materialized `64` distinct `training_eligible: false` tasks for each suite:
     - `mens/data/vuv_v2_bench/items.v1.jsonl` (`64` items; `xxh3_128:6afed71fdbb904ed9d460a44a8b8bee9`)
     - `mens/data/vox_arch_rust_bench/items.v1.jsonl` (`64` items; `xxh3_128:f35048865cfab76cf8e4471caf15fbe4`)
     - `mens/data/polyglot_ui_interop_bench/items.v1.jsonl` (`64` items; `xxh3_128:4208df3b3cd104f4864c292311659cf4`)
   - Added `crates/vox-codegen/tests/vuv_v2_heldout_oracle_test.rs` proving all `76` `.vox` solutions (`64` `vuv_v2_bench` + `12` `ui_to_vox_lift` translations) lower cleanly to `WebIrModule` and pass `validate_web_ir_with_metrics` with `0` blocking diagnostics.
   - Registered all 3 suites in `HeldoutFirewall` (`REL_SPOKE_HELDOUT_SUITES`, `10` spoke suites / `16` total frozen suites) inside `crates/vox-corpus/src/corpus/v7/decontaminate.rs` and committed their `xxh3_128` digests in `contracts/eval/heldout-digests.v1.json`.
