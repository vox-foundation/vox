# Phase 551: Combined Execution + Think Corpus & Full-Ladder (`0.8B`–`9B`) `heldout_bench_v2` Upgrade — Context

**Gathered:** 2026-11-25
**Status:** Ready for execution (`/gsd-autonomous`)
**Workstream:** `mens-eval-memory-scaling-v94`

## Phase Boundary

Unify the `v9.4` execution-verified codegen corpus (`mens/data/verified_vox_codegen_v2.jsonl`, `3,338` rows / `2,340` execution-verified) with `dogfood_v5`'s interpreter-verified verbose `<think>` traces (`467` rows) and math reasoning replay (`128` rows) into `target/dogfood_v6/train.jsonl` (`3,933` rows), validate canary-first on `0.8B` (`heldout_bench_v2` + `eval-gates-ladder.yaml` + 3×128 paired `<think>` McNemar collateral), and only after `0.8B` passes every blocking gate without lowering thresholds, advance sequentially through `2B` → `4B` → `9B` → `27B`, merging and syncing verified checkpoints and dataset bundles to Hugging Face.

## Locked Decisions

1. **Public Eval & Organic Flywheel Published First:** `brbrainerd/vox-mens-eval-vox-lang-bench` (prompts + runnable `__vox_eval_harness()` assertions, answers withheld) and `brbrainerd/vox-mens-data-vox-lang` (`3,933`-row verified corpus) + updated `brbrainerd/vox-mens-index` and `docs/src/reference/mens-models.md` publish before new ladder weights.
2. **Strict Canary-First Discipline (No Cheating):** `0.8B` must pass ALL blocking gates (`eval-gates-ladder.yaml`, 3×128 `<think>` McNemar at `alpha = 0.05`) AND beat its `v4` execution baseline (`9/64` canary / `21.7%` rescore) before launching `2B`, `4B`, `9B`, or `27B`.
3. **Chunked `lm_head` + Untied/Tied Guard:** Use `--lora-exclude-lm-head` on tied-embedding rungs (`0.8B`, `2B`, `4B`) to prevent tied-embedding collapse observed in Phase `550` (`CAP-27B-03`), with `rank=16..32, alpha=8, use_rslora=true`.
4. **Single Metal GPU Process:** Never run concurrent Metal GPU training/eval jobs.
