# Milestone v11.3 Summary — `Qwen3.5-4B` Scaled Pure On-Policy Rust Bank (`+800` Tasks)

**Date:** 2026-12-09
**Workstream:** `mens-rust-4b-scale-v113` (Phases `625`–`628`, `4/4` complete)
**Outcome:** All infrastructure, bank verification (`800/800` `rustc --edition 2024 --test`, `0` `HeldoutFirewall` overlap), pure-`4B` on-policy harvest (`858/1,368` kept), training (`mens/runs/v113-rust-4b-v1`), and fresh 80-item evaluation completed cleanly with `--no-hf-sync`. **`v113-rust-4b-v1` scored `30/80` (`37.5%`, `gains=6, losses=8, p=0.78802`) and did not clear `mens/config/eval-gates-rust-v99-4b.yaml`.**

## Phase Results

1. **Phase 625 (`BANK-01`) — Expanded Rust 2024 Task Bank (`+800` tasks):**
   - Added 10 domain modules under `crates/vox-corpus/src/corpus/rust_v98_exec/bank_v113/` (`800` net-new tasks) + `all_rust_v113_candidates()` (`1,368` unique tasks) + `--bank <v99|v113>` in `crates/vox-ml-cli/src/commands/corpus/distill_rust_rft.rs`.
   - Verified via `cargo test -p vox-corpus bank_v113_passes_100pct_zero_leakage` (`800/800` kept, `0` parse/forbidden/compile/test/token-cap/duplicate/firewall drops) and `cargo test -p vox-ml-cli --features gpu,mens-hf-hub distill_rust_rft` (`8/8` passed).
2. **Phase 626 (`RFT-01`) — Pure-`4B` On-Policy Harvest:**
   - Seeded `target/dogfood_v113/rust_onpolicy_4b_rft/distill_ckpt.jsonl` from `v103` (`568` tasks, `351` kept) and harvested all `800` new `bank_v113` tasks on Metal (`Qwen/Qwen3.5-4B`, `attempts=2`, `temp=0.7`, `top_p=0.95`, `max_tokens=512`, `max_keep_tokens=850`).
   - Final yield: **`858/1,368` kept** (`+507` net-new pure-`4B` verified solutions; `thinking=24`, `direct_rft=834`, `fallback=0`, `tok_cap=0`, `firewall=0`).
3. **Phase 627 (`TRAIN-01`) — Scaled Mix & Packed SFT Training:**
   - Built `target/dogfood_v113/rust_4b_scale_mix/train.jsonl` (`856` rows: `652` base-greedy anchors + `204` stochastic wins, `0` firewall drops, `0` truncations; provenance archived at `contracts/reports/mens-rust-4b-scale-v113-provenance.json`).
   - Trained `mens/runs/v113-rust-4b-v1` (QLoRA `rank=16, alpha=16`, packed SFT `orpo_lambda=0.0`, `lr=1.0e-5`, `epochs=2`, `seq_len=1024`, `--no-hf-sync`): Epoch 1 `loss=0.0698, val_loss=0.0350`; Epoch 2 `loss=0.0541, val_loss=0.0346` (`123` optimizer steps, `0` non-finite, `0%` skipped).
4. **Phase 628 (`GATE-01`) — Fresh 80-Item Eval & Gate:**
   - `eval-spoke --spoke rust_bench --adapter mens/runs/v113-rust-4b-v1 --max-tokens 1024 --seed 42`: **`30/80` (`37.5%`)**.
   - `eval-gate` exit `1` (`mens/runs/v113-rust-4b-v1/gate_receipt.json`): leakage clean (`8` suites, `21` files), `supervised_ratio=59.1%`, `suite.rust_bench` failed (`0.3750 < 0.4400`; `gains=6, losses=8, p=0.78802`).

## Comparison Across All `4B` Rust Spoke Runs

| Run | Data | Opt Steps | Passed | `tests_failed` | `compile_failed` | Paired vs Base (`32/80`) | `val_loss` |
|---|---|---|---|---|---|---|---|
| `Qwen/Qwen3.5-4B` base | — | — | `32/80` (`40.0%`) | `17` | `31` | — | — |
| `v103-rust-4b-v1` | `349` pure-4B (`v99`) | `49` | **`34/80` (`42.5%`)** | `16` | **`30`** | `gains=8, losses=6, p=0.395` | — |
| `v112-rust-4b-v1` | `411` off-policy + anchors | — | `29/80` (`36.2%`) | `17` | `34` | `gains=2, losses=5, p=0.938` | `0.2941` |
| `v113-rust-4b-v1` | `856` pure-4B (`v113`) | `123` | `30/80` (`37.5%`) | **`12`** | `38` | `gains=6, losses=8, p=0.788` | `0.0346` |

## Key Finding & Root Cause

- **Logic improved, syntax regressed:** `tests_failed` dropped from `17 -> 12` (`-5`), but `compile_failed` jumped from `31 -> 38` (`+7`), accounting for `6/8` losses vs base (including hallucinated stdlib names like `std::str::from_utfic` and `String::extend_from_slice`).
- **Over-stepping + easy-anchor skew:** Scaling from `349 -> 856` rows increased optimizer steps `2.5x` (`49 -> 123`) at the same `lr=1e-5` while `76%` (`652/856`) of rows were easy greedy Attempt-0 wins (`val_loss` fell to `0.0346`), causing LoRA drift away from `4B`'s base Rust stdlib syntax.
- **Implication for next step:** Offline SFT alone on `Qwen/Qwen3.5-4B` (now tested across pure-4B small, pure-4B scaled, ORPO, and off-policy distillation) peaks at `34/80` (`+2` over base). Meaningful improvement above `40%` on `4B` likely requires **online RLVR/GRPO** (with `rustc --edition 2024 --test` compile+test reward and KL anchor to base) or **training only on hard stochastic wins (`attempt_index >= 1`) with lower LR / fewer steps and higher KL/base regularization**.
