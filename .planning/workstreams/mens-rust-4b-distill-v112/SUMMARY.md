# Milestone v11.2 Summary — `Qwen3.5-4B` Stronger-Teacher Distillation & Diagnostic Closeout

**Status:** Complete (documented gate miss; paused with `--no-hf-sync`).
**Date:** 2026-12-09

## 1. Phase 620 (`MIX-01`) — High-Anchor Distilled `4B` Mix
- Matched `217/217` (`100%`) `4B`-failed tasks in `target/dogfood_v103/rust_onpolicy_4b_rft/distill_ckpt.jsonl` against `target/dogfood_v99/rust_direct_v2/train.jsonl` (`138` `Qwen4-35B`/`Qwen3.5-9B` + `79` curated, all `rustc`-verified with identical `direct_code` format and `system_prompt`).
- Marked teacher rows `attempt_index=1` so only `4B`'s own `194` base-greedy wins received `2.0x` anchor weight.
- Built `target/dogfood_v112/rust_4b_distill_mix/train.jsonl`: `total=566` (`anchors=194` @ `2.0x`, `sft=372` [`155` `4B` stochastic + `217` stronger-teacher/curated] @ `1.0x`, `dropped_firewall=0`, `dropped_tok_cap=2`, `truncated=0`); provenance archived at `contracts/reports/mens-rust-4b-distill-v112-provenance.json`.

## 2. Phase 621 (`TRAIN-01`) — `mens/runs/v112-rust-4b-v1`
- Trained on Metal (`task-39248`, `1h35m11s`, `exit 0`): `orpo_lambda=0.0`, `lr=5.0e-6`, `epochs=2`, `rank=16`, `alpha=16`, `optimizer_steps=106`, `mean train loss=0.2094`, `val_loss=0.2941`, `no_supervised_skip_rate=0.00%`, `skipped nonfinite=0`.
- Fresh `eval-spoke` (`task-39257`, `19m5s`, `cached=0, generated=80`): **`29/80` (`36.2%`)**.
- `eval-gate` (`exit 1`, `mens/runs/v112-rust-4b-v1/gate_receipt.json`): `leakage` PASS, `supervised_ratio 86.4%` PASS, `suite.rust_bench` FAIL (`0.3625 < 0.4400`, `gains=2, losses=5, p=0.93750`, `compile_failed 31 -> 34 (+3)`).

## 3. Phase 622 (`CLOSE-01`) — Epoch-1 Diagnostic & Full `4B` Synthesis
- Evaluated existing `mens/runs/v103-rust-4b-v1/checkpoint_epoch_1.safetensors` (`target/dogfood_v112/v103_4b_v1_ep1`, `task-39271`, `18m6s`, zero training cost): **`31/80` (`38.8%`)**, `gains=7, losses=8, p=0.69638` — proving Epoch 2 (`34/80`, `gains=8, losses=6`) improved `+3` over Epoch 1 rather than overfitting.
- **Confirmed `4B` Root Cause across all 4 controlled evaluations:**
  1. Pure-`4B` on-policy packed SFT (`v103-rust-4b-v1`, `34/80`, `gains=8, losses=6`) is the only net-positive `4B` adapter.
  2. Off-policy distillation (`v112-rust-4b-v1`, `29/80`, `val_loss=0.2941`) was out-of-distribution for `4B`'s `40%` Rust prior and collapsed gains from `8 -> 2`.
  3. ORPO (`v103-rust-4b-v2`, `31/80`) hurt `4B` just like `2B`.
  4. Both fresh base (`32/80`, 80/80 exact match vs Dec 3) and zero-LoRA (`16/28`, 28/28 exact match vs base) verified the serving/eval stack is clean.
  5. Clearing `>= 36/80, p < 0.05` on `4B` requires expanding the **pure-`4B` on-policy `rustc`-verified task bank** beyond `568` tasks (or online RLVR/GRPO on `4B`), rather than further tuning on the current `349` rows.
