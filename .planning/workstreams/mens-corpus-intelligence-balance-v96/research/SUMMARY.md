# Project Research Summary — Milestone `v9.6` (`mens-corpus-intelligence-balance-v96`)

## Key Findings

1. **Why `dogfood_v6` Was Both 2–3× Slower and Construct-Imbalanced:**
   - `target/dogfood_v6/train.jsonl` (`3,933` rows, `3.83 MB`) contained **`2,109` (`53.6%`) `v94_synth_exec_verified` parametric clones** from ~10–15 AST skeletons (`rover_nav_0..54`, `delim_depth_0..54`, `mod_mod_pipeline` ×200, etc.) because `v94_eval_corpus.rs` deduplicated only exact whitespace-collapsed strings.
   - Simultaneously, bare standalone `verify_completion()` filtering dropped `47.1%` (`895/1,902`) of `dogfood_v4`, collapsing `error_correction` (`304 → 6`), `test` (`123 → 17`), `query`/`mutation` (`46/43 → 12/12`), `workflow` (`10 → 2`), and `action` (`0`). That caused `2B` `v6` scale inversion on `heldout_bench` (`75.0%` vs `0.8B`'s `80.8%`) and `0.8B` `construct_richness_mean` landing at `0.125000` (`0.000` margin above `0.125`).
   - All `595` `<think>` rows in `v6` answered integer trace or math prompts (`0` `<think> -> executable .vox` codegen bridge rows), while `seq_len = 1024` + `with_system_turn` (`~430` tokens) packed only `~1.1` rows/bin and tail-truncated p95 `<think>` (`mean 1,677 chars`) and multi-turn `error_correction` rows.

2. **Zero-New-Dep Stack & Packing (`STACK.md`):**
   - Pure-Rust dual-stream Vox lexical canonicalizer (`vox_compiler::lexer::lex` + `xxh3_128` positional $\alpha$-renaming + `16×4` Tabulation MinHash LSH + exact sorted-shingle Jaccard `>= 0.72` + Greedy Farthest-Point Sampling) inside `crates/vox-corpus` with **zero new external crates or workspace crate-edges**.
   - Logarithmic cap on synthetic template clusters (`2,109 → ~225` diverse exemplars, `-89%` clone bloat), prompt-program-AST-only dedup on `<think>` traces, and uncapped human/repo/replay tiers.
   - Windowed Best-Fit Decreasing (`W-BFD`, `W = 64`) sequence packing + `seq_len = 2048` on `0.8B–9B` (and crisp `<= 450`-token `<think>` traces so `27B` has `0` tail truncations at `seq_len = 1024` below the `115.4 GB` Metal spill cliff).

3. **Target `dogfood_v7` Curriculum (`2,200` Unique Verified Rows, `FEATURES.md`):**
   - `1,700` direct `code_only` (`77.3%`) + `500` `<think>` (`22.7%`: `200` `<think> -> executable .vox` bridge rows + `130` unique Vox state/invariant traces + `170` math/symbolic replay rows).
   - 15-category quotas enforcing 14 explicit construct floors (`action >= 50`, `workflow >= 50`, `page >= 40`, `state_machine >= 180`, `error_correction >= 180` from real `vox check` diagnostics, `vox_docs_idiom_qa <= 80`) and fixing `mix-vox-lang.yaml`'s `98.3%` docs-prose fallback bug.

4. **Isolated CPU/API Pipeline & Contamination Hardening (`ARCHITECTURE.md`, `PITFALLS.md`):**
   - First-class `crates/vox-corpus/src/corpus/v7/*` + `vox-ml-cli mens corpus {distill-gaps,build-v7}` compiled under `CARGO_TARGET_DIR=target/v96_corpus_tools` (`mens-base` only, `-j 4`) while `4B` (`task-27614`) finishes undisturbed on Metal.
   - `eval_gate` leakage firewall upgraded from `v1`-only symmetric Jaccard to **8-gram containment (`post-</think>` + full-row)** across all 6 held-out benchmarks (`heldout_bench`, `heldout_bench_v2`, `heldout_bench_v2_canary`, `vox_think`, `gsm8k_think`, `math500_think`).
   - Adaptive routing evaluated on **full `166`-task `heldout_bench_v2`** + `52`-task `heldout_bench` + `3×128` `<think>` McNemar (`Branch A` Intelligence Gain → retrain small rungs + confirm large; `Branch B` Speed/Efficiency Gain → keep small rungs, fast-confirm `9B` & `27B`; `Branch C` Regression → halt & rebalance).

## Implications for Roadmap (`Phases 565–569`)

- **Phase 565 (CPU-only while `4B` runs):** Containment Leakage Firewall, Multi-Source Construct Recovery & Dual-Stream AST Deduplicator (`GUARD-01..04`, `DEDUP-01..04`).
- **Phase 566 (CPU + `vox_actor_runtime::llm` while `4B` runs):** Genuine Intelligence Gap-Fill Distillation, `<think> -> .vox` Bridge & `dogfood_v7` Assembly (`GAP-01..04`, `PACK-01..02`).
- **Phase 567 (GPU Barrier — starts after `4B` `task-27614` finishes):** Complete & Gate `4B` (`v6`), Run `dogfood_v7` Pilot on Full `166`-Task `heldout_bench_v2`, and Execute Adaptive Routing Gate (`ROUTE-01..04`).
- **Phase 568 (GPU):** Conditional Small-Rung Upgrade (`Branch A`) + High-Efficiency `9B` & `27B` Confirmation (`ROUTE-04`, `SYNC-01`).
- **Phase 569 (Network + Docs):** Hugging Face Dataset `v2` / `v1` Tags, Full 5/5 Hub & GitHub Federation Sync & Paired Intelligence-vs-Speed Report (`SYNC-01..03`).

## Sources

- [STACK.md](STACK.md)
- [FEATURES.md](FEATURES.md)
- [ARCHITECTURE.md](ARCHITECTURE.md)
- [PITFALLS.md](PITFALLS.md)
