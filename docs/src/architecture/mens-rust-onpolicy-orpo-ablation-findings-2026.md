---
title: "Rust Spoke On-Policy ORPO & Anchor Ablation Findings (2B Canary, v10.3)"
description: "Controlled four-arm Qwen3.5-2B ablation over ORPO penalty weight and base-greedy anchor weight, establishing the locked training recipe for v10.3 4B promotion."
category: "Architecture SSOTs"
topic: "mens-training"
domain: "ml"
authorship: "llm-generated"
authorship_model: "claude-opus-4-6"
status: "research"
---

# Rust Spoke On-Policy ORPO & Anchor Ablation Findings (2B Canary, v10.3)

<!-- kb:summary -->
Controlled four-arm ablation on `Qwen/Qwen3.5-2B` (`8/80` frozen `rust_bench` base) testing monolithic ORPO regularization (`orpo_lambda` in `{0.0, 0.15, 0.35}`) crossed with base-greedy anchor retention (`anchor_weight` in `{0.0, 1.0, 1.5, 2.0}`). Under identical LoRA (`rank=16`, `alpha=16`), learning rate (`1.5e-5`), two-epoch schedule, and deterministic `rust_bench` evaluation (`temperature=0`, `seed=42`, `max_tokens=1024`), packed SFT with uniform greedy anchors (`orpo_lambda=0.0`, `anchor_weight=1.0`) achieved the highest score (`18/80 = 22.5%`, `gains=11`, `losses=1`, one-sided McNemar `p=0.00317`) and lowest validation loss (`0.1488`). Omitting anchors caused two regressions and failed significance (`14/80`, `p=0.05469`), locking `(orpo_lambda=0.0, anchor_weight=1.0, include_orpo_pairs=false)` for `Qwen3.5-4B`.
<!-- /kb:summary -->

## Experimental Setup

- **Target Model:** `Qwen/Qwen3.5-2B` (`8/80` = `10.0%` frozen `rust_bench` baseline; `58` `compile_failed`, `13` `tests_failed`, `1` timeout/other).
- **Harvest & Pairing Asset:** `target/dogfood_v103/rust_onpolicy_2b_option1_ckpt.jsonl` (`307` rows: `45` `2B` greedy base anchors tagged `data_slice="anchor"`, `31` `2B` stochastic STaR wins, and `231` `rustc`-verified `Qwen/Qwen3.5-4B` `chosen` completions paired 1:1 with `2B`'s own on-policy `compile_fail`/`test_fail`/`parse_fail` `rejected` completions; `2` rows dropped at HF `seq_len=1024` ceiling, `0` held-out firewall overlaps, `0` truncated rows).
- **Fixed Hyperparameters Across All 4 Arms:** `--backend qlora`, `--tokenizer hf`, `--device metal`, `--rank 16`, `--alpha 16`, `--lr 1.5e-5`, `--batch-size 1`, `--grad-accum 4`, `--warmup 8`, `--epochs 2`, `--seq-len 1024`, `--sequence-packing`, `--token-normalized-grad-accum`, `--lora-exclude-lm-head`, `--gradient-checkpointing`, `--seed 42`.
- **Fixed Evaluation:** Fresh `vox-ml-cli mens eval-spoke --spoke rust_bench` (`temperature=0.0`, `seed=42`, `max_tokens=1024`, `cached=0, generated=80`) gated via `mens/config/eval-gates-rust-v103-2b.yaml` (`min_problem_count=80`, `min_pass_rate=0.1625`, `max_mcnemar_p=0.05`, `--no-hf-sync`).

## Four-Arm Ablation Results

| Arm | `orpo_lambda` | `anchor_weight` | ORPO Pairs | Passed (`/80`) | Gains (`b`) | Regressions (`c`) | `compile_failed` (`Δ` vs `58`) | `tests_failed` (base `13`) | McNemar `p` | Gate Verdict |
|---|---|---|---|---|---|---|---|---|---|---|
| **Base (frozen)** | — | — | — | `8/80` (`10.0%`) | — | — | `58` (`0`) | `13` | — | — |
| **Arm A (Winner)** | **`0.0`** | **`1.0`** | **`false` (`0`)** | **`18/80` (`22.5%`)** | **`11`** | **`1`** | **`48` (`-10`)** | **`13`** | **`0.00317`** | **PASS** |
| **Arm B (No anchors)** | `0.15` | `0.0` | `true` (`255`) | `14/80` (`17.5%`) | `8` | `2` | `49` (`-9`) | `16` | `0.05469` | FAIL |
| **Arm C (Canary)** | `0.15` | `1.5` | `true` (`255`) | `16/80` (`20.0%`) | `9` | `1` | `43` (`-15`) | `20` | `0.01074` | PASS |
| **Arm D (Heavy ORPO)** | `0.35` | `2.0` | `true` (`255`) | `14/80` (`17.5%`) | `8` | `2` | `48` (`-10`) | `18` | `0.05469` | FAIL |

### Training Telemetry Across Arms

| Arm | Optimizer Steps | ORPO Micro-Steps | Epoch 1 Mean Loss | Epoch 2 Mean Loss | Final `val_loss` | Final `orpo_or_loss` | Final `orpo_log_odds_margin` | Wall Time (`s`) |
|---|---|---|---|---|---|---|---|---|
| **Arm A (`λ=0.0, anchor=1.0`)** | `52` (packed) | `0` | `0.2431` | `0.2120` | `0.1488` | — | — | `823` |
| **Arm B (`λ=0.15, anchor=0.0`)** | `124` (unpacked) | `484` | `0.3517` | `0.2899` | `0.2509` | `1.9142` | `-1.7547` | `1529` |
| **Arm C (`λ=0.15, anchor=1.5`)** | `142` (unpacked) | `483` | `0.3250` | `0.2674` | `0.1491` | `1.0169` | `-0.5680` | `1509` |
| **Arm D (`λ=0.35, anchor=2.0`)** | `142` (unpacked) | `483` | `0.4855` | `0.3941` | `0.1600` | `0.9116` | `-0.3977` | `1592` |

## Key Findings

1. **Base-greedy anchors prevent behavioral drift (`Arm B` vs `Arm A/C`):** Removing the `45` greedy anchors (`Arm B`) caused `val_loss` to jump (`0.1491 -> 0.2509`), doubled regressions against base (`rust_08_run_length_encode` and `rust_22_dedup_by_key_first`), and failed `eval-gate` (`14/80`, `p=0.05469`). Anchors at `anchor_weight=1.0` or `1.5` preserved `7/8` base passes (`c=1`).
2. **ORPO sharply cuts compiler errors but trades off functional accuracy at `2B`:** Moderate ORPO (`Arm C`, `λ=0.15`) reduced `compile_failed` from `58` down to `43` (`-15`, the lowest compile error rate of all four arms) and raised `orpo_log_odds_margin` as `λ` increased (`-1.7547` -> `-0.5680` -> `-0.3977`). However, ORPO's sequence-level penalty increased semantic assertion failures (`tests_failed` rose from `13` in base/Arm A to `20` in Arm C and `18` in Arm D), while disabling sequence packing on paired rows halved packed update efficiency (`142` vs `52` optimizer steps) and kept `2B` net pass counts below packed SFT.
3. **Excess ORPO + anchor overweighting saturates (`Arm D`):** Pushing `λ=0.35` with `anchor_weight=2.0` raised training loss (`0.3941`) and `val_loss` (`0.1600`), pulling `rust_bench` back down to `14/80` (`c=2`, `p=0.05469`).

## Locked Promotion Recipe (Phase 611 `Qwen3.5-4B`)

By the pre-registered selection rule (highest `passed/80`, then fewest regressions `c`, then lowest McNemar `p`), **Arm A** is locked for `Qwen/Qwen3.5-4B` promotion (`mens/runs/v103-rust-4b-v1`):

- `--orpo-lambda 0.0`
- `--anchor-weight 1.0`
- `--include-orpo-pairs false`
- Packed QLoRA SFT (`--rank 16`, `--alpha 16`, `--lr 1.0e-5`, `--epochs 2`, `--seq-len 1024`, `--grad-accum 4`, `--warmup 8`, `--sequence-packing`, `--token-normalized-grad-accum`, `--lora-exclude-lm-head`) over the expanded `4B` RFT Round 1 + STaR Round 2 checkpoint (`target/dogfood_v103/rust_4b_mix_locked`).
