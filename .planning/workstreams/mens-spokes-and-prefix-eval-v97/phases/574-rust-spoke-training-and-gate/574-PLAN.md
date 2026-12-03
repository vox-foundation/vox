---
phase: 574
plan: 574-01..574-04
status: in_progress
requirements: [RUST-01, RUST-02, RUST-03, RUST-04]
---

# Phase 574 Plan: `rust` Authoring Spoke Training (`4B` & `9B`) & Compile/Test Gate

## Strictly Sequential 1-GPU Metal Waves
- **574-01 (`RUST-01`):** Train `Qwen/Qwen3.5-4B` `rust` QLoRA spoke (`target/dogfood_v97/rust_train/train.jsonl`, `5,500` curated rows with `18%` reasoning replay, `W-BFD`, `seq_len=2048`, `--lora-exclude-lm-head`, `--use-rslora`, `--token-normalized-grad-accum`, `--max-runtime-secs 3600`) -> `mens/runs/v97-rust-4b`.
- **574-02 (`RUST-03` 4B):** Score `mens/runs/v97-rust-4b` on `40`-item `rust_bench` vs `20/40 (50.0%)` base and run blocking `eval-gate --policy mens/config/eval-gates-rust.yaml`.
- **574-03 (`RUST-02` & `RUST-03` 9B):** Train `Qwen/Qwen3.5-9B` `rust` QLoRA spoke (`mens/runs/v97-rust-9b`, untied `lm_head`, `seq_len=2048`, `--max-runtime-secs 3600`), score on `40`-item `rust_bench` vs `30/40 (75.0%)` base, and run blocking `eval-gate`.
- **574-04 (`RUST-04`):** Update `mens/config/domain-profiles.yaml` (`rust` base pointer off legacy `Qwen3-8B` onto `Qwen3.5-4B`/`9B`) and publish `contracts/reports/mens-v97-rust-spoke-summary.json`.
