# Phase 565 Plan: Containment Leakage Firewall, Construct Recovery & AST Deduplicator

**Milestone:** `v9.6` (`mens-corpus-intelligence-balance-v96`)
**Requirements:** `GUARD-01..04`, `DEDUP-01..04`
**Execution Mode:** Parallel file-disjoint CPU waves (`CARGO_TARGET_DIR=target/v96_corpus_tools`, `-j 4`, zero GPU touch while `task-27614` runs).

## Tasks

1. **[PARALLEL-SAFE — Wave 1A]** Implement `crates/vox-corpus/src/corpus/v7/{mod,structural_dedup,ingest,harness_oracle,decontaminate}.rs`, add `mens/config/eval-gates-v96-v2.yaml` (preserving `eval-gates-ladder.yaml` untouched), and fix `mens/config/mix-vox-lang.yaml` prose fallback. Verify with `cargo test --target-dir target/v96_corpus_tools -j 4 -p vox-corpus`.
2. **[PARALLEL-SAFE — Wave 1B]** Upgrade `crates/vox-ml-cli/src/commands/mens/eval_gate/` to resolve `train_file` from `training_manifest.json` and enforce 8-gram containment (`post-</think>` + full-row) across all 6 held-out benchmarks (`heldout_bench`, `heldout_bench_v2`, `heldout_bench_v2_canary`, `vox_think`, `gsm8k_think`, `math500_think`) with mutation tests. Verify with `cargo test --target-dir target/v96_corpus_tools -j 4 -p vox-ml-cli eval_gate`.
