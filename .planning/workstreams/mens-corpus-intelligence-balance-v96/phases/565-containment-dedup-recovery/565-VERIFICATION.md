# Phase 565 Summary & Verification: Containment Leakage Firewall, Construct Recovery & AST Deduplicator

**Status:** PASSED (`8/8` requirements verified: `GUARD-01..04`, `DEDUP-01..04`)
**Build Isolation:** `CARGO_TARGET_DIR=target/v96_corpus_tools` (`mens-base` only, `-j 4`; live `4B` `task-27614` untouched)

## Verified Deliverables

1. **`vox-corpus::corpus::v7` (`crates/vox-corpus/src/corpus/v7/{mod,structural_dedup,ingest,harness_oracle,decontaminate}.rs`):**
   - Dual-stream `vox_compiler::lexer::lex` canonicalizer (`xxh3_128` positional $\alpha$-skeleton + `16×4` Tabulation MinHash LSH + exact sorted-shingle Jaccard `>= 0.72` + Greedy Farthest-Point Sampling) collapsing synthetic parametric clones (`rover_nav`, `delim_depth`) logarithmically while keeping `<think>` prompt ASTs, `(diagnostic_kind, repaired_skeleton)` pairs, and human/repo/replay tiers intact.
   - In-process `vox_compiler::eval::Interpreter` harness oracle (`verify_with_wrong_stub_rejection` anti-tautology + `scaffold_declaration_context` for `dogfood_v4` `action`/`workflow`/`page`/`query`/`mutation`/`@test`).
   - 6-suite `HeldoutFirewall` (`< 0.35` 5-gram containment, `< 0.40` 8-gram Jaccard/containment) + 14-construct floor & tail-truncation guard.
   - `10/10` `corpus::v7` unit tests + `320` in-process `vox-corpus` library tests passing (`0.14s`).
2. **`eval_gate` 6-Suite 8-Gram Containment Firewall (`crates/vox-ml-cli/src/commands/mens/eval_gate/{check_run,leakage,mod,tests}.rs`):**
   - Resolves active `train_file` / `data_dir` from `training_manifest.json` and `train-record.json` across `response`, `completion`, `output`, `vox_code`, and `messages`.
   - Enforces 8-gram containment (`post-</think>` + full-row) across `heldout_bench`, `heldout_bench_v2`, `heldout_bench_v2_canary`, `vox_think`, `gsm8k_think`, and `math500_think`, proven by mutation tests (`79/79` `eval_gate` tests passing; `0` false positives on `dogfood_v6`).
3. **Configs (`mens/config/eval-gates-v96-v2.yaml`, `mens/config/mix-vox-lang.yaml`):**
   - Dedicated `166`-task `heldout_bench_v2` gate config added (`eval-gates-ladder.yaml` untouched); `mix-vox-lang.yaml` 98.3% docs-prose fallback fixed.
