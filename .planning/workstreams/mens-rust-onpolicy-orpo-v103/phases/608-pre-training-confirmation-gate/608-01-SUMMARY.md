# Phase 608 Summary — Blocking Pre-Training Verification (`VERIFY-01`)

- **Phase:** 608 (`pre-training-confirmation-gate`)
- **Requirement:** `VERIFY-01`
- **Status:** `complete` (unblocks Phases 609–611)

## Outcomes

1. **`VERIFY-01(a)` — Scoped crate unit suites:**
   - All Phase 605–607 crate checks passed on the current tree with no intervening code edits (`vox-plugin-host` 64 lib + 9 integration tests, `vox-tensor` 50 tests, `vox-plugin-mens-candle-core` 103 lib + `sameness_gate`, `vox-plugin-mens-candle-metal` 98 lib / 3 ignored, `cargo check -p vox-plugin-mens-candle-cuda` exit `0`, `vox-populi` `training_text` 6 tests, `vox-ml-cli` `distill_rust_rft` 7 tests + `rust_spoke_mix` 2 tests + `plugin_heal` 2 tests + `eval_spoke` 8 tests).
2. **`VERIFY-01(b)` — `<= 10`-optimizer-step ORPO smoke train on `Qwen/Qwen3.5-0.8B`:**
   - Seeded `target/dogfood_v103/smoke_0_8b_rft/distill_ckpt.jsonl` and backfilled 7 greedy `"rejected"` failures on stochastic-win tasks (`Qwen/Qwen3.5-2B` greedy at `--max-tokens 768 --max-keep-tokens 650`; note `0.8B` greedy at `384` produced `0` parseable rejected completions due to unclosed `<think>` / length cap).
   - Built `target/dogfood_v103/smoke_0_8b_mix_full` (`total_rows=262`, `orpo_paired_rows=5`, `dropped_firewall=0`, `truncated_at_seq_len=0`), sliced to `100` rows in `target/dogfood_v103/smoke_0_8b_mix/train.jsonl` with all `5` ORPO pairs upfront.
   - Executed `mens train` on `Qwen/Qwen3.5-0.8B` (`grad_accum=10`, `epochs=1`, `--orpo-lambda 0.25`, `wall_secs=82.93s`): `9` optimizer steps (`<= 10`), finite ORPO metrics (`orpo_steps=3`, `orpo_sft_loss=18.47659`, `orpo_or_loss=0.80930`, `orpo_log_odds_margin=-0.22021`), `peak_metal_allocated_bytes=5181183022`, `capped=false`, and `151/151` LoRA `B` tensors non-zero in `candle_qlora_adapter.safetensors` (`max_abs=0.0049956`).
3. **`VERIFY-01(c)` — Guarded serving round-trip (`base` vs `--adapter`):**
   - `eval-spoke --spoke rust_bench --base-model Qwen/Qwen3.5-0.8B --limit 5 --max-tokens 256 --seed 42` succeeded for both `base5.json` (`0/5`, `generated=5`) and `adapt5.json` (`0/5`, `generated=5`).
   - All `5/5` evaluated items in `adapt5.ckpt.jsonl` differed in content and byte length from `base5.ckpt.jsonl`.
4. **`VERIFY-01(d)` — Live `GUARD-01` stale dylib refusal & `sync-local-plugin` heal:**
   - Diagnosed and avoided non-interactive macOS Keychain hang in `vox_secrets::resolve_secret` via `VOX_SECRETS_BACKEND=env_only`, plus `.cargo/bin` on `PATH` for `rust_bench` subprocess compilation.
   - Verified `VOX_PLUGINS_DIR=target/dogfood_v103/guard_smoke_plugins target/release/vox-ml-cli mens eval-spoke ...` exited `1` in `<1s` reporting installed SHA3-256 (`466ef791...`), workspace SHA3-256 (`94e1af60...`), and `sync-local-plugin`.
   - Synced both `target/dogfood_v103/guard_smoke_plugins` and `~/Library/Application Support/vox/plugins/mens-candle-metal/0.6.0/` to SHA3-256 `94e1af60788abcdd963cbfcb07499dc85a917123b38bb660144368c93e6d9ed0` (`exit 0`).
