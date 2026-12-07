# Phase 608 Context — Pre-Training Confirmation Gate (`VERIFY-01`)

**Milestone:** v10.3 (`mens-rust-onpolicy-orpo-v103`)
**Requirements:** `VERIFY-01` (blocking gate for Phases `609`–`611`)

## Gate Requirements
1. **`VERIFY-01(a)`:** All scoped tests for touched crates (`vox-tensor`, `vox-plugin-host`, `vox-plugin-mens-candle-core`, `vox-plugin-mens-candle-metal --lib`, `vox-populi`, `vox-ml-cli`, `cargo check -p vox-plugin-mens-candle-cuda`) pass with `0` failures.
2. **`VERIFY-01(d)`:** Fresh release builds (`vox-plugin-mens-candle-metal` and `vox-ml-cli --features gpu,mens-hf-hub`); stale scratch plugin fails closed naming both SHA3-256 digests + `sync-local-plugin`; `sync-local-plugin` heals scratch dir AND live `~/Library/Application Support/vox/plugins/mens-candle-metal/0.6.0/`.
3. **`VERIFY-01(b)`:** `<= 10`-optimizer-step ORPO smoke train on `Qwen/Qwen3.5-0.8B` completes cleanly with finite `loss`, finite `orpo_sft_loss`, finite `orpo_or_loss`, and non-zero LoRA `B` tensor delta.
4. **`VERIFY-01(c)`:** Guarded `eval-spoke` serving round-trip (`limit=5`) on the `0.8B` smoke adapter vs `0.8B` base loads through the guarded plugin and produces completions that differ from base.
