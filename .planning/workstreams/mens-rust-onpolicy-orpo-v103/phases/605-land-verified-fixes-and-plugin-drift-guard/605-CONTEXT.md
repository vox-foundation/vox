# Phase 605 Context — Land Verified Fixes & Plugin Drift Guard

**Milestone:** v10.3 (`mens-rust-onpolicy-orpo-v103`)
**Requirements:** `LAND-01`, `GUARD-01`

## Decision & Context
1. Uncommitted v9.9 fixes on `feat/v9.9-all-spokes-all-sizes` (serving `NF4(W) + LoRA` arm, prefix cache env/toggle plumbing, `profiles.rust` ChatML/hyperparam wiring, cache-first HF snapshot resolution in `hub.rs`, `rust2024_hard.rs`, and `distill-rust-rft` dedup/provenance) are empirically verified and must be re-verified via scoped tests and documented with exact scoped commit manifests for the user/driver (`00-core.md` prohibits agent `git add`/`git commit`).
2. Previously, `vox-plugin-host` loaded `~/Library/Application Support/vox/plugins/mens-candle-metal/0.6.0/libvox_plugin_mens_candle_metal.dylib` silently even when `target/release/libvox_plugin_mens_candle_metal.dylib` had been rebuilt locally, masking fixes. `GUARD-01` closes this fail-closed by comparing SHA3-256 digests whenever running in a workspace checkout with a built release plugin artifact, and adding `vox-ml-cli mens sync-local-plugin` to atomically install the dylib and update `Plugin.toml` `[plugin.payload.artifacts-sha3]`.
