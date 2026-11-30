# Phase 569 Summary & Verification: Hugging Face Dataset `v2`/`v1` Tagging, 5/5 Hub & GitHub Sync & Final Before/After Report

**Status:** PASSED (`3/3` requirements verified: `SYNC-01..03`)

## Verified Deliverables

1. **`SYNC-01` — Immutable Hugging Face Dataset Releases:**
   - `brbrainerd/vox-mens-data-vox-lang`: live (`2,070` rows, `cf9d8df9a45c7470fb24dbd18c6027df`), immutable Git tags `v1` (`26a1dc5a3d5f2790b9ce7f804ef5d93f11ad1f0e`) and `v2` (`2cd98f2bc8a1214ec7ffa37ec153ef838c16565b`) verified via `/api/datasets/brbrainerd/vox-mens-data-vox-lang/refs`.
   - `brbrainerd/vox-mens-eval-vox-lang-bench`: live (`172` contamination-safe prompts/harnesses, held-out answers withheld), immutable Git tag `v1` (`f5e8a343a05524d016b83fc36791e0342b825163`) verified via `/api/datasets/brbrainerd/vox-mens-eval-vox-lang-bench/refs`.
2. **`SYNC-02` — 5/5 Model Rungs, Index, Playground Space, Rendered Card Lints & 9-Item Collection:**
   - Idempotent `vox-ml-cli mens hub sync --namespace brbrainerd` reports `in_sync` and `passed` for all 5/5 rungs (`0.8B v4` `f00f2783...`, `2B v3` `c7dec2e5...`, `4B v2` `66073398...`, `9B v2` `bbba2d39...`, `27B v1` `332d02fd...`).
   - `brbrainerd/vox-mens-index` (`69a5f9bd8059a95dd8208e7815802d8cbdfa6279`), `brbrainerd/vox-mens-playground` (`67c77964a8924f94d642f181789611fec83ec01f`, `RUNNING`), and all 9 items in HF Collection `brbrainerd/voxmens-fine-tuned-qwen35-and-qwen38-coding-models-6afabbcd95c64cce971327dd` verified public and live; `lints_hold_on_rendered_cards_dir` passed with `0` errors across all 5 model cards + `vox-mens-index`.
3. **`SYNC-03` — Final Ladder Summary Report, Docs & Federated GitHub Mirrors:**
   - Recorded complete Before/After speed, memory, `heldout_bench` (`52`), `heldout_bench_v2` (`166` + 9-category matrix), and `3×128` `<think>` McNemar p-values in [mens-v96-ladder-summary.json](../../../../contracts/reports/mens-v96-ladder-summary.json).
   - Updated [mens-models.md](../../../../docs/src/reference/mens-models.md), [mens-v96-corpus-intelligence-balance-research-2026.md](../../../../docs/src/architecture/mens-v96-corpus-intelligence-balance-research-2026.md), and root [README.md](../../../../README.md) (`vox-doc-pipeline --lint-only` clean), and verified federated satellite mirrors (`vox-foundation/voxlang.org` and `vox-foundation/vox-axis`) already cover `0.8B`–`27B` + dataset/index links cleanly with zero stale revisions.
