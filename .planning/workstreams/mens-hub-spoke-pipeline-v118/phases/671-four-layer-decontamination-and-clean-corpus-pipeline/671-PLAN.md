# Phase 671 Execution Plan: 4-Layer Decontamination, Clean Corpus Rebuild & `n >= 105` Suites

## Parallel Slice Topology (Zero File Overlap)
- **Slice 671-A (`[PARALLEL-SAFE]`)** — `crates/vox-corpus/src/corpus/v7/decontaminate.rs`
  - Upgrade `HeldoutFirewall` with `FourLayerDecontaminateConfig`, 13-gram 50%-span matching, `.vox` (`VoxDualStream`) + Rust (`syn::File`) Type-2 AST clone hashing + route-literal collision detection, `SemanticEmbedder` trait + `DeterministicHashedEmbedder` ($\tau \ge 0.80$), `BorderlineAdjudicator` ($0.75 \le \text{score} < 0.80$ quarantine), `filter_rows_four_layer`, and additive `REL_V118_POWERED_SUITES` / `verify_v118_powered_digests`.
- **Slice 671-B (`[PARALLEL-SAFE]`)** — `crates/vox-corpus/src/corpus/v118_powered_suites.rs`, `mens/data/v118_powered/*.v1.jsonl`, `contracts/eval/heldout-digests.v2.json`, `contracts/mens/frozen-baselines/README.md`
  - Author & materialize 11 oracle-verified suites (`5` x `108`-item primary suites, `5` x `36`-item sealed confirmation splits, `1` x `48`-item `humaneval_vox_control`) with zero `v1` or primary/sealed overlap and readonly digest verification.
- **Slice 671-C (`[PARALLEL-SAFE]`)** — `crates/vox-corpus/src/corpus/corpus_readiness.rs`, `crates/vox-ml-cli/src/commands/corpus/build_spoke_dataset.rs`, `crates/vox-ml-cli/src/commands/corpus/mod.rs`, `mens/data/train/v11_vox_lang/RECIPE.md`
  - Add canonical VUV v2 primitive registry (`scroll_area` etc.), React/JSX & `/recipes` quarantine filters, permissive license guard, `build-spoke-dataset` CLI (`70/20/10` mix, `--max-anchor-ratio 0.35`, VUV v2 gapfill, Hammer 2.1 / CIPR masking), and `RECIPE.md` deprecation notice.

## Coordinator Integration & Verification
1. Wire `v118_powered_suites` in `crates/vox-corpus/src/corpus/mod.rs` and new `v7` re-exports in `crates/vox-corpus/src/corpus/v7/mod.rs`.
2. Format modified `.rs` files via `rustfmt --edition 2024`.
3. Verify: `cargo test -p vox-corpus --lib`, `cargo test -p vox-ml-cli --lib corpus`, `cargo run -p vox-arch-check`.
