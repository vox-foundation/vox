---
phase: 551-combined-execution-verified-think-corpus-full-ladder-0-8b-9b
plan: 01
type: execute
wave: 1
depends_on: [550]
files_modified:
  - target/dogfood_v6/train.jsonl
  - contracts/reports/mens-ladder-v2-upgrade.json
autonomous: true
requirements: [LADDER-V2-01, LADDER-V2-02, LADDER-V2-03, LADDER-V2-04]
---

# Plan 551-01: Combined `dogfood_v6` Corpus, Canary Proof & Full-Ladder Upgrade

## Tasks

1. **Task 1 (`LADDER-V2-01`):** Materialize `target/dogfood_v6/train.jsonl` (`3,933` rows: `3,338` `verified_vox_codegen_v2` + `467` `dogfood_v5` execution-verified `<think>` traces + `128` math replay) preserving native ChatML/systemless fields, and confirm `< 0.40` 8-gram Jaccard clean against `heldout_bench`, `heldout_bench_v2`, and all three `128`-item reasoning slices.
2. **Task 2 (`LADDER-V2-02`):** Train `0.8B` canary on `target/dogfood_v6` (`mens/runs/qwen3.5-0.8b`, chunked `lm_head`, `--lora-exclude-lm-head`, `rank=16, alpha=8, lr=1.0e-4, epochs=2, seq_len=1024`), evaluate on `heldout_bench` (`52` tasks), `heldout_bench_v2_canary` (`64` tasks) + `heldout_bench_v2` (`166` tasks), and 3×128 `<think>` collateral gate (`eval-gate --policy mens/config/eval-gates-ladder.yaml`). Stop and fix if `0.8B` fails any gate or regresses vs `v4`.
3. **Task 3 (`LADDER-V2-03`):** Once `0.8B` passes cleanly, merge & push `0.8B` `v3`, then advance sequentially through `2B` → `4B` → `9B` → `27B` (each gated on `eval-gates-ladder.yaml` + `heldout_bench_v2` before merge & push).
4. **Task 4 (`LADDER-V2-04`):** Record full 5-rung before/after scores in `contracts/reports/mens-ladder-v2-upgrade.json`, refresh `vox-mens-index`, `vox-mens-playground`, `vox-mens-eval-vox-lang-bench`, and `vox-mens-data-vox-lang`, and write `551-SUMMARY.md` + `551-VERIFICATION.md`.
