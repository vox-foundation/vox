# Phase 605 Summary — Land Verified Fixes & Plugin Drift Guard

**Status:** Complete (`LAND-01`, `GUARD-01`)

## What Was Built (`GUARD-01`)
- Added `StaleWorkspaceArtifactError` and `LoadError::StaleWorkspaceArtifact` to [crates/vox-plugin-host/src/errors.rs](file:///Users/brbrainerd/dev/vox/crates/vox-plugin-host/src/errors.rs), reporting both SHA3-256 digests and the one-command sync path `target/release/vox-ml-cli mens sync-local-plugin --plugin <id>`.
- Implemented `check_plugin_freshness_at_roots`, `verify_installed_plugin_matches_workspace_build`, `sync_local_workspace_plugin_at_roots`, `sync_local_workspace_plugin`, and 2 unit tests in [crates/vox-plugin-host/src/lib.rs](file:///Users/brbrainerd/dev/vox/crates/vox-plugin-host/src/lib.rs).
- Wired `verify_installed_plugin_matches_workspace_build` fail-closed before plugin loading in [plugin_heal.rs](file:///Users/brbrainerd/dev/vox/crates/vox-ml-cli/src/commands/mens/plugin_heal.rs), [reasoning_eval.rs](file:///Users/brbrainerd/dev/vox/crates/vox-ml-cli/src/commands/mens/reasoning_eval.rs), and [backend_candle_qlora.rs](file:///Users/brbrainerd/dev/vox/crates/vox-populi/src/mens/tensor/backend_candle_qlora.rs).
- Added `vox mens sync-local-plugin --plugin <id>` CLI subcommand in [mens_tail_subcommands.rs](file:///Users/brbrainerd/dev/vox/crates/vox-ml-cli/src/commands/mens/populi/mens_tail_subcommands.rs) and [dispatch.rs](file:///Users/brbrainerd/dev/vox/crates/vox-ml-cli/src/commands/mens/populi/dispatch.rs).

## Scoped Commit Manifests (`LAND-01`, for user/driver)
> Concurrent `vox-gui/**`, `vox-account/**`, `contracts/telemetry/account-subject.v1.schema.json`, and `axis-*` workstream files are excluded from all commits below.

1. **Commit 1 — Serving `NF4(W) + LoRA` delta fix & prefix-cache plumbing:**
   - Message: `fix(mens): keep NF4 base + LoRA adapter arm separate in Metal/CUDA serving and wire prefix cache toggle`
   - Files: `patches/peft-rs-1.0.3/src/adapters/lora.rs`, `patches/qlora-rs-1.0.5/src/qlora.rs`, `crates/vox-plugin-mens-candle-core/src/merge.rs`, `crates/vox-plugin-mens-candle-metal/src/model.rs`, `crates/vox-plugin-mens-candle-metal/src/inference.rs`, `crates/vox-plugin-mens-candle-cuda/src/inference.rs`
2. **Commit 2 — `profiles.rust` ChatML/hyperparam wiring & cache-first HF snapshot lookup:**
   - Message: `feat(mens): wire Rust domain profile ChatML/hyperparams and offline cache-first HF snapshot resolution`
   - Files: `scripts/rust_system_prompt.txt`, `mens/config/domain-profiles.yaml`, `crates/vox-plugin-mens-candle-core/src/config.rs`, `crates/vox-plugin-mens-candle-core/src/training_text.rs`, `crates/vox-plugin-mens-candle-metal/src/candle_qlora_train/mod.rs`, `crates/vox-plugin-mens-candle-cuda/src/candle_qlora_train/mod.rs`, `crates/vox-populi/src/mens/hub.rs`, `crates/vox-populi/src/mens/tensor/domain_profiles.rs`, `crates/vox-populi/src/mens/tensor/training_config.rs`, `crates/vox-populi/src/mens/tensor/training_text.rs`, `crates/vox-ml-cli/src/commands/mens/populi/train_arm.rs`, `crates/vox-ml-cli/src/commands/schola/train/mod.rs`, `crates/vox-ml-cli/src/commands/schola/train/gpu.rs`
3. **Commit 3 — Rust 2024 hard task bank, distiller dedup, & v9.9 provenance reports:**
   - Message: `feat(corpus): add 64-task Rust 2024 hard bank, distill-rust-rft dedup, and v9.9 provenance reports`
   - Files: `crates/vox-corpus/src/corpus/rust_v98_exec/bank_v99/rust2024_hard.rs`, `crates/vox-corpus/src/corpus/rust_v98_exec/bank_v99/mod.rs`, `crates/vox-ml-cli/src/commands/corpus/distill_rust_rft.rs`, `contracts/reports/mens-rust-direct-clean-v99-provenance.json`, `contracts/reports/mens-rust-direct-v2-v99-provenance.json`, `contracts/reports/mens-rust-onpolicy-4b-rft-v99-provenance.json`, `contracts/reports/mens-rust-rft-concise-v99-provenance.json`
4. **Commit 4 — Installed-plugin SHA3 drift guard & `sync-local-plugin` (`GUARD-01`):**
   - Message: `fix(plugin-host): fail closed on stale workspace plugin dylibs and add mens sync-local-plugin`
   - Files: `crates/vox-plugin-host/src/errors.rs`, `crates/vox-plugin-host/src/lib.rs`, `crates/vox-populi/src/mens/tensor/backend_candle_qlora.rs`, `crates/vox-ml-cli/src/commands/mens/plugin_heal.rs`, `crates/vox-ml-cli/src/commands/mens/reasoning_eval.rs`, `crates/vox-ml-cli/src/commands/mens/populi/mens_tail_subcommands.rs`, `crates/vox-ml-cli/src/commands/mens/populi/dispatch.rs`
