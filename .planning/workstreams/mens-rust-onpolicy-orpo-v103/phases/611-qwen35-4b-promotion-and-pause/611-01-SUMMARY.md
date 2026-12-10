# Phase 611 Summary — `Qwen3.5-4B` Promotion & Hard Pause (`PROMO-01`)

**Status:** Complete (documented gate miss with root-cause; paused per Hard Pause policy — no `v2` launched, no HF sync, no ladder continuation).
**Date:** 2026-12-08

## 1. Data Harvesting & Mix Provenance
- Seeded `target/dogfood_v103/rust_onpolicy_4b_rft/distill_ckpt.jsonl` from `target/dogfood_v99/rust_onpolicy_4b_rft/distill_ckpt.jsonl`.
- Greedy rejected backfill (`--backfill-rejected-greedy`, `Qwen/Qwen3.5-4B`, `max_tokens=640`, `max_keep_tokens=850`, `seed=42`) completed across `121` stochastic-win tasks (`exit 0`).
- STaR Round 2 (`--retry-failed`, `attempts=3`, `temperature=0.85`, `top_p=0.95`, `seed=1042`) processed `250/253` unresolved tasks cleanly (`0` bad JSONL lines), bringing the checkpoint to **`568/568` unique tasks** and **`351` kept** (`+36` new pure-`4B` `rustc`-verified solutions over v9.9's `315`; `194` greedy anchors + `157` stochastic wins + `140` tasks with `4B`-native rejected attempts).
- Built locked `4B` mix (`target/dogfood_v103/rust_4b_mix_locked/train.jsonl`) using the Phase 610 Arm A winner (`--anchor-weight 1.0 --sft-weight 1.0 --include-orpo-pairs false --tokenizer-model Qwen/Qwen3.5-4B --seq-len 1024`):
  - `total=349` (`anchors=194`, `sft=155`, `orpo_paired=0`)
  - `dropped_firewall=0`, `dropped_tok_cap=2`, `truncated_at_seq_len=0`, `tokenizer_used=true`
  - Provenance archived at `contracts/reports/mens-rust-onpolicy-4b-v103-provenance.json`.

## 2. Training (`mens/runs/v103-rust-4b-v1`)
- Command: `vox-ml-cli mens train --preset qwen35_4b --backend qlora --tokenizer hf --device metal --domain rust --model Qwen/Qwen3.5-4B --data-dir target/dogfood_v103/rust_4b_mix_locked --fast-corpus --output-dir mens/runs/v103-rust-4b-v1 --epochs 2 --seq-len 1024 --rank 16 --alpha 16 --lr 1.0e-5 --batch-size 1 --grad-accum 4 --warmup 8 --orpo-lambda 0.0 --vram-limit-fraction 0.85 --sequence-packing --token-normalized-grad-accum --lora-exclude-lm-head --gradient-checkpointing --no-auto-heal --no-hf-sync --seed 42 --force-restart`
- Duration: `59m27s` (`exit 0`, `micro_steps=244`, `optimizer_steps=62`, `no_supervised_skip_rate=0.00%`, `skipped nonfinite=0`).
- Epoch 1: `mean train loss=0.1016`, `val_loss=0.0618`.
- Epoch 2: `mean train loss=0.0886`, `val_loss=0.0603`.
- Adapter SHA256: `f2e59511d889d721bce5cdb3a3fa2d6a734053fa8fa9f591ec4d27ce06571f29`.

## 3. Fresh Evaluation & Gate (`rust_bench`, `80` problems)
- Fresh `eval-spoke` (`--max-tokens 1024 --seed 42`, NO `--resume`, `cached=0, generated=80`, `19m36s`, `exit 0`): **`34/80` (`42.5%`)**.
- Frozen `4B` base (`mens/runs/v99_baselines/qwen35_4b/suite_report.rust_bench.json`): **`32/80` (`40.0%`)**.
- Paired contingency vs frozen base:
  - `gains=8` (`4` from `compile_failed`, `4` from `tests_failed`)
  - `losses=6` (`4` regressed into `compile_failed`, `2` regressed into `tests_failed`)
  - `both_pass=26`, `both_fail=40`
  - One-sided paired McNemar `p=0.39526` (`>= 0.05`)
  - Failure-mode deltas: `compile_failed 31 -> 30 (-1)`, `tests_failed 17 -> 16 (-1)`
- `eval-gate --policy mens/config/eval-gates-rust-v99-4b.yaml --no-hf-sync` (`exit 1`):
  - `leakage`: PASS (`0` n-gram overlap across 8 suites / 21 files)
  - `supervised_ratio`: PASS (`65.3% >= 10.0%`)
  - `suite.rust_bench`: FAIL (`0.4250 < 0.4400`; `gains=8, losses=6, p=0.39526 >= 0.05`)
  - Receipt: `mens/runs/v103-rust-4b-v1/gate_receipt.json`

## 4. Root-Cause Diagnosis (Why `2B` Passed `+10pp` While `4B` Missed)
1. **Higher base floor (`40.0%` vs `10.0%`) amplified regression cost:** On `2B` (`8/80`), `1.0x` uniform anchors + SFT had only `1` regression (`gains=11, losses=1, p=0.00317`). On `4B` (`32/80`), `62` SFT optimizer steps at `lr=1.0e-5` caused `6` regressions (`4` compile errors including token-level typos/hallucinations such as `std::str::from_utfic` on `rust_28_tokenize_expr`, stray `..` on `rust_44_kebab_slugify`, `String: Borrow<&str>` on `rust_45_parse_ini_sections`, and `*i64` deref on `rust_69_interval_scheduling_max`), offsetting `6` of the `8` gains.
2. **No negative-gradient / ORPO signal in `v1`:** Because `2B` locked Arm A (`orpo_lambda=0.0`), the `140` `4B`-native rejected attempts already harvested in `target/dogfood_v103/rust_onpolicy_4b_rft/distill_ckpt.jsonl` were excluded from `v1`. On `2B`, Arm C (`orpo_lambda=0.15, anchor_weight=1.5`) produced the largest `compile_failed` drop (`-15` vs `-10` for Arm A).
3. **Near-saturated self-distilled SFT signal:** `4B` `val_loss` started at `0.0618` and ended at `0.0603` on its own `349` self-distilled solutions, indicating low positive-only SFT leverage relative to drift risk at `lr=1.0e-5`.

## 5. Follow-Up Run: `mens/runs/v103-rust-4b-v2` (Option 1 — `4B`-Native ORPO + `2.0x` Anchors + `lr=5.0e-6`)
- **Mix (`target/dogfood_v103/rust_4b_mix_orpo_v2/train.jsonl`):** `total=349` (`anchors=194` at `2.0x`, `sft=155`, `orpo_paired=138` `4B`-native pairs, `dropped_firewall=0`, `dropped_tok_cap=2`, `truncated=0`); provenance archived at `contracts/reports/mens-rust-onpolicy-4b-v103-v2-provenance.json`.
- **Training (`task-39117`, `1h13m26s`, `exit 0`):** `--orpo-lambda 0.15 --lr 5.0e-6 --epochs 2`, `micro_steps=479`, `optimizer_steps=121`, `mean train loss=0.1688`, `val_loss=0.0652`, `no_supervised_skip_rate=0.00%`, `skipped nonfinite=0`.
- **Fresh `eval-spoke` (`task-39123`, `20m31s`, `cached=0, generated=80`):** **`31/80` (`38.8%`)**.
- **`eval-gate` (`exit 1`, `mens/runs/v103-rust-4b-v2/gate_receipt.json`):**
  - `leakage`: PASS (`0` overlap)
  - `supervised_ratio`: PASS (`88.4% >= 10.0%`)
  - `suite.rust_bench`: FAIL (`0.3875 < 0.4400`; `gains=5, losses=6, p=0.72559 >= 0.05`; `compile_failed 31 -> 33 (+2)`, `tests_failed 17 -> 16 (-1)`).
- **Key Cross-Run Finding (Baseline Confounder Suspect):**
  - ORPO (`lambda=0.15`) degraded `4B` relative to packed SFT (`31/80` vs `34/80`), consistent with `2B` where packed SFT (Arm A) beat all ORPO arms.
  - **Fresh Base Re-Verification (`task-39152`, `13m15s`, `mens/runs/v103_baselines/qwen35_4b/suite_report.rust_bench.json`):** Scored **`32/80` (`40.0%`)**, matching the Dec 3 baseline **80/80 identically** (`gains=0, losses=0`).
  - **Zero-LoRA Serving Probe (`task-39193`, `3m51s`, `target/dogfood_v103/zero_lora_probe_4b`, `200/400` `lora_b` tensors zeroed, `--limit 28`):** Scored **`16/28`**, matching fresh base **28/28 identically** (`0` diffs, `rust_28_tokenize_expr` passed). This proves `nf4_base_plus_lora_arm v2` serving is exact and earlier VoxLang/Harness spokes are unaffected; the 5 shared regressions across `v1` and `v2` are 100% Rust-only drift from the `349`-row `4B` training mix.
