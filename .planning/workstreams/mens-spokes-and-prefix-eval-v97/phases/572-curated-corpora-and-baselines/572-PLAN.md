---
phase: 572
plan: 572-01..572-05
status: in_progress
requirements: [DATA-01, DATA-02, DATA-03, DATA-04]
---

# Phase 572 Plan: Curated `rust` & `harness`/Tool Spoke Corpora & Base Baselines

## Wave 1 (`[PARALLEL-SAFE]`, 100% File-Disjoint CPU Code & Config)
- **572-01 (`DATA-01`, `rust` v97 Curation):** `crates/vox-corpus/src/corpus/rust_authoring.rs`, `mens/config/mix-rust.yaml`
  - Add `build_rust_v97_corpus(repo_root, out_dir)` that curates raw Rust rows (`mens/data/mix_sources/rust_source.jsonl` + `target/dogfood/rust_authoring.validated.jsonl` + `target/dogfood/rust_pairs.validated.jsonl` if present) down to `3,500–5,500` verified rows via `syn::parse_file` syntax check (never creating `crates/_corpus_verify_tmp`), orphan-`&self` / out-of-context filtering, `rust_bench::scan_forbidden` alignment, `16×4` MinHash + Greedy FPS clone capping (`v7::dedup`), `<= 1,850`-token tail guard, ~15–20% reasoning replay, and fail-closed 8-suite decontamination (`HeldoutFirewall::load_all_spoke_suites`).
  - Exclude `vox_rust_review` from `mens/config/mix-rust.yaml` and point `optional: false` at `target/dogfood_v97/rust/train_v97.jsonl`.
  - Emit provenance JSON (`contracts/reports/mens-rust-corpus-v97-provenance.json`).
- **572-02 (`DATA-02`, `harness` v97 Curation):** `crates/vox-corpus/src/corpus/harness_union.rs`, `mens/config/{mix-harness.yaml,mix-tool-selection.yaml,mix-argument-generation.yaml}`
  - Add `build_harness_v97_corpus(repo_root, out_dir)` that harvests and curates `2,000–3,500` secret-redacted, JSON-Schema-validated workspace tool-selection, argument-generation, GSD workflow, and multi-turn error-recovery trajectories (both XML `<tool_call><function=...>` and JSON envelopes; zero hardcoded vendor model strings), deduplicated via `v7::dedup` and verified zero-leakage against all 8 suites (`HeldoutFirewall::load_all_spoke_suites`), outputting:
    - `target/dogfood_v97/harness/train_mono_v97.jsonl`
    - `target/dogfood_v97/harness/train_tool_selection_v97.jsonl`
    - `target/dogfood_v97/harness/train_argument_generation_v97.jsonl`
  - Update `mix-harness.yaml`, `mix-tool-selection.yaml`, and `mix-argument-generation.yaml` to reference these curated `target/dogfood_v97/harness/*.jsonl` files with `optional: false`.
  - Emit provenance JSON (`contracts/reports/mens-harness-corpus-v97-provenance.json`).
- **572-03 (`DATA-03`, Clean-Checkout Mix Registry & Path Sanitizer):** `crates/vox-corpus/src/training/mix_prepare.rs`, `crates/vox-corpus/src/corpus/mix/{mod.rs,tests.rs}`
  - Extend `is_declared_generated_mix_source` in `mix_prepare.rs` so clean-checkout CI passes when `.gitignore`d `target/dogfood_v97/**` and `mens/data/*.jsonl` generated sources are absent on disk while remaining `optional: false` fail-closed at mix runtime.
  - Normalize paths written into `*.mix_report.json` in `corpus/mix/mod.rs` to workspace-relative forward-slash strings (zero `/Users/...` or `C:\...` host paths).

## Wave 2 (`[SEQUENTIAL]`, CLI Wire-Up, Release Build & Materialization)
- **572-04:** Wire `vox-ml-cli mens corpus build-rust-v97` and `build-harness-v97`, rebuild release `vox-ml-cli --features gpu,execution-api` (after `pgrep -fl vox-ml-cli` preflight), materialize curated `rust` and `harness` mixes, and write `contracts/reports/mens-{rust,harness}-corpus-v97-provenance.json`.

## Wave 3 (`[SEQUENTIAL]`, 1-GPU Metal Unadapted Baselines)
- **572-05 (`DATA-04`):** Sequentially run unadapted baselines (`1` GPU process at a time, Phase `570` prefix-KV cache active) on `Qwen/Qwen3.5-4B`, `Qwen/Qwen3.5-9B`, `microsoft/FrogNano-4B-2609`, and `XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B` across `agent_episodes` (`72`), `rust_bench` (`40`), and `3×128` `<think>` collateral, writing `contracts/reports/mens-v97-spoke-baselines.json`.
