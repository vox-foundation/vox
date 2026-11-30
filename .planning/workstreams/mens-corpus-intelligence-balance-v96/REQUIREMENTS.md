# Requirements: Milestone `v9.6` (`mens-corpus-intelligence-balance-v96`)

**Defined:** 2026-11-26
**Core Value:** Balance MENS training speed and genuine coding/reasoning intelligence by eliminating cloned synthetic bloat, restoring full-language Vox constructs & compiler-repair traces, hardening contamination gates across all 6 held-out suites, and routing small-rung retraining vs. `9B`/`27B` confirmation strictly on paired 166-task execution evidence.

## v1 Requirements

### 1. Contamination Firewall & Structural Deduplication (`GUARD`, `DEDUP`)

- [x] **GUARD-01**: `eval-gate` resolves the active corpus from `training_manifest.json` (`train_file`) and checks 8-gram **containment** (`post-</think>` and full-row) across all 6 held-out benchmarks (`heldout_bench`, `heldout_bench_v2`, `heldout_bench_v2_canary`, `vox_think`, `gsm8k_think`, `math500_think`).
- [x] **GUARD-02**: Corpus synthesis and assembly enforce a strict `< 0.35` 5-gram / `< 0.40` 8-gram containment & Jaccard ceiling against all 6 held-out benchmarks and forbid `fit_to_seq_len` tail-truncation of `</think>` or closing `}`.
- [x] **GUARD-03**: Pre-train corpus gate enforces `construct_richness_mean >= 0.150` and 14 explicit construct floors (`action >= 50`, `workflow >= 50`, `page >= 40`, `actor >= 25`, `state_machine >= 180`, `error_correction >= 180`, `math_replay >= 128`).
- [x] **GUARD-04**: Dedicated `mens/config/eval-gates-v96-v2.yaml` evaluates `166`-task `heldout_bench_v2` into `eval_local_v2_report.json` without mutating `mens/config/eval-gates-ladder.yaml` (`policy_blake3` preserved).
- [x] **DEDUP-01**: Zero-new-dependency `crates/vox-corpus/src/corpus/v7/structural_dedup.rs` implements dual-stream `vox_compiler::lexer::lex` canonicalization (`xxh3_128` positional $\alpha$-renaming + `16×4` Tabulation MinHash LSH + sorted-shingle Jaccard `>= 0.72`).
- [x] **DEDUP-02**: Mode-aware deduplication caps synthetic template clusters logarithmically via Greedy Farthest-Point Sampling (`2,109 -> ~225` rows), deduplicates `<think>` traces strictly on prompt `.vox` AST, keys `error_correction` on `(diagnostic_code, repaired_ast)`, and keeps human/repo/replay tiers uncapped.
- [x] **DEDUP-03**: Multi-source ingestion (`crates/vox-corpus/src/corpus/v7/ingest.rs`) recovers dropped `dogfood_v4`/`dogfood_v5` constructs (`action`, `workflow`, `page`, `query`, `mutation`, `test`, `error_correction`) using declaration-context scaffolding where needed and fixes `mix-vox-lang.yaml`'s `98.3%` docs-prose fallback.
- [x] **DEDUP-04**: All Phase 565–566 corpus tools compile and test under isolated `CARGO_TARGET_DIR=target/v96_corpus_tools` (`mens-base` only, `-j 4`) without touching `target/release/vox-ml-cli` or Metal while `4B` (`task-27614`) runs.

### 2. Intelligence Gap-Fill, `<think>` Bridge & Packing (`GAP`, `PACK`)

- [x] **GAP-01**: First-class `vox-ml-cli mens corpus distill-gaps` synthesizes distinct (`1` problem per row, zero numeric cloning) Vox tasks via `vox_actor_runtime::llm` (Clavis secrets, MIT/Apache-2.0 allowlist) across `algorithm`, `state_machine`, `string_parsing`, `data_structures`, `matrix_grid`, and first-class Vox constructs (`action`, `workflow`, `page`, `actor`).
- [x] **GAP-02**: Every synthesized codegen row passes in-process `vox_compiler::eval::Interpreter` harness execution AND an anti-tautology `wrong_stub` negative check (`harness_oracle.rs`).
- [x] **GAP-03**: `dogfood_v7` includes `~200` `<think> -> executable .vox` bridge rows (`<= 384` reasoning tokens) plus `~200` real `vox check` compiler-diagnostic `error_correction` rows, `~130` unique-program Vox `<think>` state/invariant traces, and `>= 128` (`~170`) hash-disjoint math replay rows.
- [x] **GAP-04**: `vox-ml-cli mens corpus build-v7` stages `target/dogfood_v7/train.jsonl` (`2,000–2,400` unique verified rows, `~40%+` fewer tokens than `dogfood_v6`), synchronizes `mens/config/mix.yaml` (`target/dogfood/train_mixed.jsonl`), and writes BLAKE3 provenance (`contracts/reports/mens-corpus-v7-provenance.json`).
- [x] **PACK-01**: Trainer sequence packer upgrades from online Next-Fit to Epoch-Windowed Best-Fit Decreasing (`W-BFD`, `W = 64` + bin shuffle) with unit tests verifying block-diagonal doc isolation and zerointra-epoch `<think>` ordering bias.
- [x] **PACK-02**: Rung recipes pair `seq_len = 2048` on `0.8B`–`9B` with `seq_len = 1024` + v9.4 256-row chunked `lm_head` on `27B` so `27B` stays safely below the `115.4 GB` Metal working-set spill cliff with `0` truncated rows.

### 3. `4B` Completion & Adaptive Ladder Routing (`ROUTE`)

- [x] **ROUTE-01**: Wait for active `4B` `dogfood_v6` training (`task-27614`) to complete naturally before any new GPU job; run full `heldout_bench` (`52`), `heldout_bench_v2` (`166`), `3×128` `<think>` McNemar collateral, and `eval-gate`, merging and pushing `4B` `v2` if all blocking gates pass.
- [x] **ROUTE-02**: Once Metal is idle, rebuild release `vox-ml-cli` + Metal plugin cleanly and run the `dogfood_v7` pilot (`0.8B`, plus `2B` tiebreaker when `0.8B` is borderline), scoring paired item-by-item against `v6` on full `166`-task `heldout_bench_v2`, `52`-task `heldout_bench`, and `3×128` `<think>` McNemar slices.
- [x] **ROUTE-03**: Emit machine-readable routing verdict (`contracts/reports/mens-v96-routing-decision.json`) selecting **Branch A (`Intelligence Gain`)** (`heldout_bench >= 80.8%` + McNemar collateral pass + `>= +3.0 pp` / `p <= 0.05` on `166`-task `v2` unblocking `state_machine` & `string_parsing` → retrain small rungs then `9B`/`27B`), **Branch B (`Efficiency/Speed Gain`)** (`[-1.8 pp, +3.0 pp)` equivalence + `>= 30%` wall-time savings → keep gated `0.8B`/`2B`/`4B` and fast-confirm `9B` & `27B`), or **Branch C (`Halt & Rebalance`)**.
- [x] **ROUTE-04**: Execute the selected ladder path strictly sequentially on Metal (`1` GPU process at a time, zero lowered gate thresholds, every promoted rung passing `eval-gates-ladder.yaml` including `27B` `vox_think` McNemar `alpha = 0.05` before `merge-qlora` and `--push`).

### 4. Hugging Face & Federated GitHub Release Sync (`SYNC`)

- [x] **SYNC-01**: Publish updated `brbrainerd/vox-mens-data-vox-lang` (`dogfood_v7` + provenance, immutable `v2` tag) and `brbrainerd/vox-mens-eval-vox-lang-bench` (immutable `v1` tag, answers withheld) via `vox-ml-cli mens hub dataset --push`.
- [x] **SYNC-02**: Sync all 5/5 gated model rungs (`0.8B`, `2B`, `4B`, `9B`, `27B`), `brbrainerd/vox-mens-index`, `brbrainerd/vox-mens-playground` Space, and the 9-item HF Collection, passing `lints_hold_on_rendered_cards_dir` with plain cross-platform English.
- [x] **SYNC-03**: Record final paired Before/After speed + execution + `<think>` table in `contracts/reports/mens-v96-ladder-summary.json` and `docs/src/reference/mens-models.md`, syncing federated README mirrors (`vox-foundation/{voxlang.org,vox-axis}`) if model versions/links change.

## Future Requirements

- **MOE-01**: Native Candle Metal 4-bit grouped-GEMM QLoRA support for sparse MoE bases (`Qwen3.6-35B-A3B`).
- **DPO-V7-01**: Iterative online DPO pass on `27B` execution failure pairs after `v9.6` SFT baseline lands.

## Out of Scope

- Adding external AST/LSH/embedding crates (`tree-sitter`, `gaoya`, `fastembed`, `ort`) or `vox-similarity` crate-edge exceptions — pure-Rust `vox-compiler::lexer` + `xxhash-rust` already solves Type-1/2/3 clone pruning in `< 100 ms`.
- Lowering any `eval-gates-ladder.yaml` threshold (`pass_at_k`, `anti_stub`, `leakage`, or McNemar `alpha = 0.05`).
- Interrupting `4B` (`task-27614`) mid-training.

## Traceability

| Requirement | Phase | Status |
|---|---|---|
| `GUARD-01..04`, `DEDUP-01..04` | Phase 565 | Completed |
| `GAP-01..04`, `PACK-01..02` | Phase 566 | Completed |
| `ROUTE-01..03` | Phase 567 | Completed |
| `ROUTE-04` | Phase 568 | Completed |
| `SYNC-01..03` | Phase 569 | Completed |
